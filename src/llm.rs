use crate::models::{Financing, Intent, Lang};

pub struct LLMExtractor {
    http: reqwest::Client,
    api_base: String,
    api_key: String,
    model: String,
}

#[derive(Debug, Default, Clone)]
pub struct LeadUpdate {
    pub lang: Option<Lang>,
    pub intent: Option<Intent>,
    pub budget_aed: Option<u64>,
    pub area: Option<String>,
    pub timeline_months: Option<u32>,
    pub financing: Option<Financing>,
    pub name: Option<String>,
    pub slot_hint: Option<String>,
    pub escalation: bool,
}

pub fn system_prompt() -> String {
    "You extract structured real-estate lead data from one incoming WhatsApp \
message sent to a Dubai broker. Reply with ONLY a JSON object, no prose, no \
code fences, using exactly these keys: \
{\"language\":\"en|ru|ar\",\"intent\":\"buy|rent|null\",\"budget_aed\":<integer or null>,\
\"area\":\"<string or null>\",\"timeline_months\":<integer or null>,\
\"financing\":\"cash|mortgage|unspecified|null\",\"name\":\"<string or null>\",\
\"slot\":\"today|tomorrow|null\",\"escalation\":<true|false>}. \
Rules: convert budgets to a single integer in AED (\"1.5m\" or \"1.5 млн\" or \
\"1,500,000\" -> 1500000; \"800k\" -> 800000); for rent, budget_aed is the \
monthly rent. timeline_months: integer estimate (\"next month\" -> 1, \
\"3 months\" -> 3, \"a year\" -> 12, \"just looking/browsing/no rush\" -> 24). \
name: only if the person states a name. slot: today/tomorrow only if they \
clearly pick one of those days. escalation: true if they ask for a human, \
agent, or to stop talking to a bot. language: from the script/dialect of the \
message (Arabic script -> ar, Cyrillic -> ru, else en). Use null for anything \
not stated. Never invent values."
        .to_string()
}

impl LLMExtractor {
    pub fn new(api_base: String, api_key: String, model: String) -> Self {
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .expect("reqwest client");
        LLMExtractor {
            http,
            api_base: api_base.trim_end_matches('/').to_string(),
            api_key,
            model,
        }
    }

    pub async fn extract(&self, stage: &str, text: &str) -> Result<LeadUpdate, String> {
        let url = format!("{}/chat/completions", self.api_base);
        let body = serde_json::json!({
            "model": self.model,
            "temperature": 0,
            "messages": [
                {"role": "system", "content": system_prompt()},
                {"role": "user", "content": format!("Current conversation stage: {stage}\nMessage: {text}")}
            ]
        });
        let resp = self
            .http
            .post(url)
            .bearer_auth(&self.api_key)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("LLM request failed: {e}"))?;
        let status = resp.status();
        if !status.is_success() {
            let t = resp.text().await.unwrap_or_default();
            return Err(format!("LLM API returned {status}: {t}"));
        }
        let v: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
        let content = v["choices"][0]["message"]["content"]
            .as_str()
            .ok_or("LLM response missing choices[0].message.content")?;
        parse_response(content).ok_or_else(|| "LLM returned unparseable JSON".to_string())
    }
}

pub fn parse_response(raw: &str) -> Option<LeadUpdate> {
    let cleaned = raw.trim();
    let cleaned = cleaned
        .strip_prefix("```json")
        .or_else(|| cleaned.strip_prefix("```"))
        .unwrap_or(cleaned);
    let cleaned = cleaned
        .strip_suffix("```")
        .unwrap_or(cleaned)
        .trim();
    let start = cleaned.find('{')?;
    let end = cleaned.rfind('}')? + 1;
    let v: serde_json::Value = serde_json::from_str(&cleaned[start..end]).ok()?;

    let lang = v["language"].as_str().and_then(|s| match s.to_lowercase().as_str() {
        "en" => Some(Lang::En),
        "ru" => Some(Lang::Ru),
        "ar" => Some(Lang::Ar),
        _ => None,
    });
    let intent = v["intent"].as_str().and_then(|s| match s.to_lowercase().as_str() {
        "buy" => Some(Intent::Buy),
        "rent" => Some(Intent::Rent),
        _ => None,
    });
    let budget_aed = num_u64(&v["budget_aed"]);
    let area = v["area"]
        .as_str()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("null"));
    let timeline_months = v["timeline_months"].as_u64().map(|n| n.min(36) as u32);
    let financing = v["financing"].as_str().and_then(|s| match s.to_lowercase().as_str() {
        "cash" => Some(Financing::Cash),
        "mortgage" => Some(Financing::Mortgage),
        _ => None,
    });
    let name = v["name"]
        .as_str()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("null"));
    let slot_hint = v["slot"].as_str().and_then(|s| match s.to_lowercase().as_str() {
        "today" => Some("today".to_string()),
        "tomorrow" => Some("tomorrow".to_string()),
        _ => None,
    });
    let escalation = v["escalation"].as_bool().unwrap_or(false);

    Some(LeadUpdate {
        lang,
        intent,
        budget_aed,
        area,
        timeline_months,
        financing,
        name,
        slot_hint,
        escalation,
    })
}

fn num_u64(v: &serde_json::Value) -> Option<u64> {
    match v {
        serde_json::Value::Number(n) => n.as_u64().or_else(|| n.as_f64().map(|f| f as u64)),
        serde_json::Value::String(s) => {
            let t = s.replace(',', "");
            t.trim().parse::<u64>().ok()
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_json() {
        let u = parse_response(
            r#"{"language":"ru","intent":"buy","budget_aed":1500000,"area":"Dubai Marina","timeline_months":3,"financing":"mortgage","name":"Елена","slot":"tomorrow","escalation":false}"#,
        )
        .unwrap();
        assert_eq!(u.lang, Some(Lang::Ru));
        assert_eq!(u.intent, Some(Intent::Buy));
        assert_eq!(u.budget_aed, Some(1_500_000));
        assert_eq!(u.timeline_months, Some(3));
        assert_eq!(u.financing, Some(Financing::Mortgage));
        assert_eq!(u.name.as_deref(), Some("Елена"));
        assert_eq!(u.slot_hint.as_deref(), Some("tomorrow"));
    }

    #[test]
    fn parses_fenced_json_with_prose() {
        let u = parse_response("Here you go:\n```json\n{\"budget_aed\":\"800,000\",\"slot\":\"today\",\"escalation\":true}\n```");
        let u = u.unwrap();
        assert_eq!(u.budget_aed, Some(800_000));
        assert_eq!(u.slot_hint.as_deref(), Some("today"));
        assert!(u.escalation);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_response("sorry, I cannot help").is_none());
    }
}
