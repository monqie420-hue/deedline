use serde_json::json;

pub struct WhatsAppSender {
    http: reqwest::Client,
    token: String,
    phone_number_id: String,
}

pub fn message_payload(to: &str, body: &str) -> serde_json::Value {
    json!({
        "messaging_product": "whatsapp",
        "recipient_type": "individual",
        "to": to,
        "type": "text",
        "text": {
            "preview_url": false,
            "body": body
        }
    })
}

pub fn messages_url(phone_number_id: &str) -> String {
    format!("https://graph.facebook.com/v21.0/{phone_number_id}/messages")
}

impl WhatsAppSender {
    pub fn new(token: String, phone_number_id: String) -> Self {
        WhatsAppSender {
            http: reqwest::Client::new(),
            token,
            phone_number_id,
        }
    }

    pub async fn send_text(&self, to: &str, body: &str) -> Result<(), String> {
        let resp = self
            .http
            .post(messages_url(&self.phone_number_id))
            .bearer_auth(&self.token)
            .json(&message_payload(to, body))
            .send()
            .await
            .map_err(|e| format!("request failed: {e}"))?;
        let status = resp.status();
        if !status.is_success() {
            let text = resp.text().await.unwrap_or_default();
            return Err(format!("Graph API returned {status}: {text}"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_matches_cloud_api_shape() {
        let p = message_payload("971500000000", "hello");
        assert_eq!(p["messaging_product"], "whatsapp");
        assert_eq!(p["recipient_type"], "individual");
        assert_eq!(p["to"], "971500000000");
        assert_eq!(p["type"], "text");
        assert_eq!(p["text"]["body"], "hello");
    }

    #[test]
    fn url_includes_phone_number_id() {
        assert_eq!(
            messages_url("123456"),
            "https://graph.facebook.com/v21.0/123456/messages"
        );
    }
}
