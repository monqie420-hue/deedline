use crate::lang;
use crate::llm::LeadUpdate;
use crate::models::{Financing, Intent, Lang, Lead, Leads, Outbound, Stage, TenantConfig};

pub fn lead_key(cfg: &TenantConfig, from: &str) -> String {
    format!("{}|{}", cfg.display_phone, from)
}

pub fn handle_inbound(
    cfg: &TenantConfig,
    leads: &mut Leads,
    from: &str,
    text: &str,
    hint: Option<&LeadUpdate>,
) -> Vec<Outbound> {
    let key = lead_key(cfg, from);
    let detected = lang::detect(text);
    let is_new = !leads.contains_key(&key);
    let lead = leads
        .entry(key)
        .or_insert_with(|| Lead::new(from, detected));
    if is_new {
        lead.lang = hint.and_then(|h| h.lang).unwrap_or(detected);
    }
    apply_hint(lead, hint);

    let mut out = Vec::new();

    let wants_human = hint.map(|h| h.escalation).unwrap_or(false) || is_escalation(text);
    if !matches!(lead.stage, Stage::HandedOff | Stage::Escalated) && wants_human {
        lead.stage = Stage::Escalated;
        let body = lang::escalated(lead.lang, &cfg.agent_name);
        out.push(Outbound {
            to: from.to_string(),
            body,
            to_broker: false,
        });
        out.push(broker_notify(cfg, lead, "Lead asked for a human — take over now"));
        return out;
    }

    let mut just_nurtured = false;

    match lead.stage {
        Stage::New => {
            lead.stage = Stage::Intent;
            let body = lang::greeting(lead.lang, &cfg.business_name, &cfg.agent_name);
            out.push(Outbound {
                to: from.to_string(),
                body,
                to_broker: false,
            });
        }
        Stage::Intent => {
            if lead.intent.is_none() {
                lead.intent = parse_intent(text);
            }
            if lead.intent.is_none() {
                miss(lead, &mut out, cfg);
                return out;
            }
            lead.misses = 0;
        }
        Stage::Budget => {
            if lead.budget_aed.is_none() {
                lead.budget_aed = parse_budget(text);
            }
            if lead.budget_aed.is_none() {
                miss(lead, &mut out, cfg);
                return out;
            }
            lead.misses = 0;
        }
        Stage::Area => {
            if lead.area.is_none() {
                lead.area = clean(text);
            }
            if lead.area.is_none() {
                miss(lead, &mut out, cfg);
                return out;
            }
            lead.misses = 0;
        }
        Stage::Timeline => {
            if lead.timeline_months.is_none() {
                lead.timeline_months = parse_timeline(text);
            }
            if lead.timeline_months.is_none() {
                miss(lead, &mut out, cfg);
                return out;
            }
            lead.misses = 0;
        }
        Stage::Financing => {
            if lead.financing.is_none() {
                lead.financing = Some(parse_financing(text));
            }
            lead.misses = 0;
        }
        Stage::Name => {
            if lead.name.is_none() {
                lead.name = first_word(text);
            }
            if lead.name.is_none() {
                miss(lead, &mut out, cfg);
                return out;
            }
            lead.misses = 0;
        }
        Stage::Booking => {
            let slot = hint
                .and_then(|h| h.slot_hint.clone())
                .or_else(|| parse_slot(text))
                .unwrap_or_else(|| "today 6:00 PM".to_string());
            lead.viewing_slot = Some(slot);
            lead.misses = 0;
            lead.stage = Stage::HandedOff;
            let agent = cfg.agent_name.clone();
            let slot_str = lead.viewing_slot.clone().unwrap_or_default();
            let slot_disp = lang::slot_display(lead.lang, &slot_str);
            let body = lang::confirm(lead.lang, &agent, &slot_disp);
            out.push(Outbound {
                to: from.to_string(),
                body,
                to_broker: false,
            });
            out.push(broker_notify(cfg, lead, "New qualified lead — viewing booked"));
            return out;
        }
        Stage::Nurture => {
            let months = hint
                .and_then(|h| h.timeline_months)
                .or_else(|| parse_timeline(text));
            match months {
                Some(m) if m < 24 => {
                    lead.timeline_months = Some(m);
                    lead.misses = 0;
                    lead.stage = Stage::Timeline;
                }
                _ => {
                    let body = lang::nurture_more(lead.lang, &cfg.agent_name);
                    out.push(Outbound {
                        to: from.to_string(),
                        body,
                        to_broker: false,
                    });
                    out.push(broker_notify(cfg, lead, "💬 Nurture lead follow-up"));
                    return out;
                }
            }
        }
        Stage::HandedOff | Stage::Escalated => {
            let body = lang::relayed(lead.lang, &cfg.agent_name);
            out.push(Outbound {
                to: from.to_string(),
                body,
                to_broker: false,
            });
            out.push(broker_notify(cfg, lead, &format!("💬 Follow-up from lead: “{text}”")));
            return out;
        }
    }

    skip_answered(lead);
    if lead.stage == Stage::Nurture {
        just_nurtured = true;
    }

    if just_nurtured {
        let body = lang::nurture(lead.lang, &cfg.agent_name);
        out.push(Outbound {
            to: from.to_string(),
            body,
            to_broker: false,
        });
        out.push(broker_notify(
            cfg,
            lead,
            "Long-timeline lead — nurture sequence armed (day 3 / day 14)",
        ));
    } else if !matches!(lead.stage, Stage::HandedOff | Stage::Escalated) {
        let body = ask_for(lead.stage, lead.lang, cfg, lead);
        out.push(Outbound {
            to: from.to_string(),
            body,
            to_broker: false,
        });
    }

    out
}

fn apply_hint(lead: &mut Lead, hint: Option<&LeadUpdate>) {
    let Some(h) = hint else { return };
    if lead.intent.is_none() {
        lead.intent = h.intent;
    }
    if lead.budget_aed.is_none() {
        lead.budget_aed = h.budget_aed;
    }
    if lead.area.is_none() {
        lead.area = h.area.clone();
    }
    if lead.timeline_months.is_none() {
        lead.timeline_months = h.timeline_months;
    }
    if lead.financing.is_none() {
        lead.financing = h.financing;
    }
    if lead.name.is_none() {
        lead.name = h.name.clone().map(|n| n.chars().take(30).collect());
    }
}

fn skip_answered(lead: &mut Lead) {
    loop {
        match lead.stage {
            Stage::Intent if lead.intent.is_some() => lead.stage = Stage::Budget,
            Stage::Budget if lead.budget_aed.is_some() => lead.stage = Stage::Area,
            Stage::Area if lead.area.is_some() => lead.stage = Stage::Timeline,
            Stage::Timeline => {
                if let Some(m) = lead.timeline_months {
                    if m >= 24 {
                        lead.stage = Stage::Nurture;
                    } else if lead.intent == Some(Intent::Rent) {
                        lead.stage = Stage::Name;
                    } else {
                        lead.stage = Stage::Financing;
                    }
                } else {
                    break;
                }
            }
            Stage::Financing if lead.financing.is_some() => lead.stage = Stage::Name,
            Stage::Name if lead.name.is_some() => lead.stage = Stage::Booking,
            _ => break,
        }
    }
}

fn miss(lead: &mut Lead, out: &mut Vec<Outbound>, cfg: &TenantConfig) {
    lead.misses += 1;
    if lead.misses >= 2 {
        lead.stage = Stage::Escalated;
        let body = lang::escalated(lead.lang, &cfg.agent_name);
        out.push(Outbound {
            to: lead.phone.clone(),
            body,
            to_broker: false,
        });
        out.push(broker_notify(cfg, lead, "Lead seems confused — take over now"));
    } else {
        let body = format!(
            "{}{}",
            lang::reprompt(lead.lang),
            ask_for(lead.stage, lead.lang, cfg, lead)
        );
        out.push(Outbound {
            to: lead.phone.clone(),
            body,
            to_broker: false,
        });
    }
}

fn ask_for(stage: Stage, l: Lang, cfg: &TenantConfig, lead: &Lead) -> String {
    match stage {
        Stage::Intent => lang::ask_intent(l),
        Stage::Budget => lang::ask_budget(l, lead.intent),
        Stage::Area => lang::ask_area(l),
        Stage::Timeline => lang::ask_timeline(l),
        Stage::Financing => lang::ask_financing(l),
        Stage::Name => lang::ask_name(l, &cfg.agent_name),
        Stage::Booking => {
            lang::offer_slots(l, lead.name.as_deref().unwrap_or(""), &cfg.agent_name)
        }
        _ => lang::greeting(l, &cfg.business_name, &cfg.agent_name),
    }
}

pub fn parse_intent(text: &str) -> Option<Intent> {
    let t = text.to_lowercase();
    if t.contains("rent")
        || t.contains("аренд")
        || t.contains("куплю")
        || t.contains("إيجار")
        || t.contains("استئجار")
    {
        return Some(Intent::Rent);
    }
    if t.contains("buy")
        || t.contains("purchase")
        || t.contains("off-plan")
        || t.contains("off plan")
        || t.contains("куп")
        || t.contains("شراء")
        || t.contains("استثمار")
    {
        return Some(Intent::Buy);
    }
    None
}

pub fn parse_budget(text: &str) -> Option<u64> {
    let t: String = text
        .to_lowercase()
        .chars()
        .filter(|c| *c != ',')
        .collect();
    let chars: Vec<char> = t.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            let mut num = String::new();
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                num.push(chars[i]);
                i += 1;
            }
            let mut rest = String::new();
            while i < chars.len() && rest.trim().is_empty() {
                rest.push(chars[i]);
                i += 1;
            }
            while i < chars.len() && chars[i].is_alphabetic() {
                rest.push(chars[i]);
                i += 1;
            }
            let r = rest.trim();
            let mult: u64 = if r.starts_with('m') || r.starts_with("млн") {
                1_000_000
            } else if r.starts_with('k') || r.starts_with("к") {
                1_000
            } else {
                1
            };
            let v: f64 = num.parse().ok()?;
            return Some((v * mult as f64) as u64);
        }
        i += 1;
    }
    None
}

pub fn parse_timeline(text: &str) -> Option<u32> {
    let t = text.to_lowercase();
    if t.contains("just look")
        || t.contains("browsing")
        || t.contains("just exploring")
        || t.contains("exploring")
        || t.contains("no rush")
        || t.contains("curious")
        || t.contains("пока смотрю")
        || t.contains("спешки")
    {
        return Some(24);
    }
    if t.contains("asap")
        || t.contains("this month")
        || t.contains("next month")
        || t.contains("immediately")
        || t.contains("срочно")
    {
        return Some(1);
    }
    let toks: Vec<&str> = t
        .split(|c: char| c == ',' || c == '!' || c == '?' || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .collect();
    for (i, w) in toks.iter().enumerate() {
        if let Ok(n) = w.parse::<u32>() {
            let next = toks.get(i + 1).copied().unwrap_or("");
            if next.starts_with("month") || next.starts_with("месяц") || next.starts_with("شهر") {
                return Some(n.min(36));
            }
            if next.starts_with("year")
                || next.starts_with("год")
                || next.starts_with("عام")
                || next.starts_with("سنة")
            {
                return Some(n.saturating_mul(12).min(36));
            }
        }
    }
    if t.contains("year") || t.contains("год") || t.contains("سنة") {
        return Some(12);
    }
    if t.contains("week") || t.contains("недел") || t.contains("أسبوع") {
        return Some(1);
    }
    None
}

pub fn parse_financing(text: &str) -> Financing {
    let t = text.to_lowercase();
    if t.contains("mortgage")
        || t.contains("loan")
        || t.contains("approved")
        || t.contains("ипотек")
        || t.contains("кредит")
        || t.contains("تمويل")
    {
        Financing::Mortgage
    } else if t.contains("cash") || t.contains("налич") || t.contains("نقد") {
        Financing::Cash
    } else {
        Financing::Unspecified
    }
}

pub fn parse_slot(text: &str) -> Option<String> {
    let t = text.to_lowercase();
    if t.contains("today")
        || t.contains("сегодня")
        || t.contains("اليوم")
        || t.contains("18:00")
        || t.contains("6 pm")
        || t.contains("6pm")
        || t.contains("evening")
    {
        return Some("today 6:00 PM".to_string());
    }
    if t.contains("tomorrow")
        || t.contains("завтра")
        || t.contains("غدا")
        || t.contains("11:00")
        || t.contains("11 am")
        || t.contains("11am")
        || t.contains("morning")
    {
        return Some("tomorrow 11:00 AM".to_string());
    }
    None
}

fn is_escalation(text: &str) -> bool {
    let t = text.to_lowercase();
    t.contains("agent")
        || t.contains("human")
        || t.contains("real person")
        || t.contains("speak to some")
        || t.contains("менеджер")
        || t.contains("оператор")
        || t.contains("челов")
        || t.contains("موظف")
        || t.contains("اتصل بي")
}

fn clean(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let s: String = trimmed.chars().take(60).collect();
    Some(s)
}

fn first_word(text: &str) -> Option<String> {
    text.split_whitespace()
        .next()
        .map(|w| w.chars().take(30).collect())
}

fn badge(cfg: &TenantConfig, lead: &Lead) -> &'static str {
    let budget_ok = match lead.intent {
        Some(Intent::Rent) => lead
            .budget_aed
            .map(|b| b >= cfg.min_rent_monthly_aed)
            .unwrap_or(false),
        _ => lead
            .budget_aed
            .map(|b| b >= cfg.min_budget_aed)
            .unwrap_or(false),
    };
    let time_ok = lead
        .timeline_months
        .map(|t| t <= cfg.max_timeline_months)
        .unwrap_or(false);
    if budget_ok && time_ok {
        "🔥 HOT"
    } else if budget_ok || time_ok {
        "🌡 WARM"
    } else {
        "🧊 NURTURE"
    }
}

pub fn broker_notify(cfg: &TenantConfig, lead: &Lead, headline: &str) -> Outbound {
    let budget = lead
        .budget_aed
        .map(fmt_aed)
        .unwrap_or_else(|| "-".to_string());
    let timeline = lead
        .timeline_months
        .map(|m| format!("{m} mo"))
        .unwrap_or_else(|| "-".to_string());
    let name = lead.name.clone().unwrap_or_else(|| "-".to_string());
    let intent = lead
        .intent
        .map(|i| i.label().to_string())
        .unwrap_or_else(|| "-".to_string());
    let financing = lead
        .financing
        .map(|f| f.label().to_string())
        .unwrap_or_else(|| "-".to_string());
    let slot = lead
        .viewing_slot
        .clone()
        .unwrap_or_else(|| "-".to_string());
    let body = format!(
        "{} — {}\nBusiness: {}\nName: {} | Lang: {}\nIntent: {} | Budget: AED {}\nArea: {} | Timeline: {}\nFinancing: {} | Slot: {}\nChat with lead: +{}\nReply here to take over the conversation.",
        badge(cfg, lead),
        headline,
        cfg.business_name,
        name,
        lead.lang.code(),
        intent,
        budget,
        lead.area.clone().unwrap_or_else(|| "-".to_string()),
        timeline,
        financing,
        slot,
        lead.phone,
    );
    Outbound {
        to: cfg.broker_phone.clone(),
        body,
        to_broker: true,
    }
}

fn fmt_aed(v: u64) -> String {
    let s = v.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        out.push(c);
        let rem = s.len() - i - 1;
        if rem > 0 && rem % 3 == 0 {
            out.push(',');
        }
    }
    out
}
