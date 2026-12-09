use std::collections::HashMap;

use lead_agent::models::{Lead, TenantConfig};
use lead_agent::web::{self, AppState};

fn state() -> AppState {
    let cfg = TenantConfig {
        business_name: "Marina Horizons Realty".to_string(),
        agent_name: "Amira".to_string(),
        display_phone: "971561234567".to_string(),
        broker_phone: "971561234567".to_string(),
        min_budget_aed: 1_000_000,
        min_rent_monthly_aed: 8_000,
        max_timeline_months: 6,
    };
    let mut configs = HashMap::new();
    configs.insert(cfg.display_phone.clone(), cfg);
    web::new_state(configs, HashMap::new(), None, None)
}

async fn exchange(port: u16, request: &str) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    stream.flush().await.unwrap();
    let mut buf = vec![0u8; 65536];
    let n = stream.read(&mut buf).await.unwrap();
    String::from_utf8_lossy(&buf[..n]).to_string()
}

#[tokio::test]
async fn webhook_verification_and_conversation() {
    let router = web::build_router(state());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

    let res = exchange(
        port,
        "GET /webhook?hub.mode=subscribe&hub.verify_token=vibe-demo-token&hub.challenge=CHALLENGE_12345 HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    )
    .await;
    assert!(res.contains("200 OK"), "verification failed: {res}");
    assert!(res.contains("CHALLENGE_12345"), "challenge missing: {res}");

    let bad = exchange(
        port,
        "GET /webhook?hub.mode=subscribe&hub.verify_token=wrong&hub.challenge=X HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    )
    .await;
    assert!(bad.contains("forbidden"));

    let body1 = r#"{"entry":[{"changes":[{"value":{
        "metadata":{"display_phone_number":"971561234567"},
        "messages":[{"from":"971501234567","text":{"body":"Hi, anything in JVC?"},"type":"text"}]
    }}]}]}"#;
    let res = exchange(
        port,
        &format!(
            "POST /webhook HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body1.len(),
            body1
        ),
    )
    .await;
    assert!(res.contains("EVENT_RECEIVED"), "post failed: {res}");

    let body2 = r#"{"entry":[{"changes":[{"value":{
        "metadata":{"display_phone_number":"971561234567"},
        "messages":[{"from":"971501234567","text":{"body":"buy, around 1.2m, JVC, next month, cash, Dana"},"type":"text"}]
    }}]}]}"#;
    let res = exchange(
        port,
        &format!(
            "POST /webhook HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body2.len(),
            body2
        ),
    )
    .await;
    assert!(res.contains("EVENT_RECEIVED"));

    let health = exchange(port, "GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").await;
    assert!(health.contains("ok"));
}

#[test]
fn lead_lifecycle_reaches_handoff() {
    let cfg = TenantConfig {
        business_name: "B".to_string(),
        agent_name: "A".to_string(),
        display_phone: "1".to_string(),
        broker_phone: "1".to_string(),
        min_budget_aed: 1_000_000,
        min_rent_monthly_aed: 8_000,
        max_timeline_months: 6,
    };
    let mut leads = HashMap::new();
    let script = [
        "hi",
        "buy",
        "1.2m",
        "JVC",
        "next month",
        "cash",
        "Dana",
        "tomorrow 11am",
    ];
    let mut last_stage = None;
    for msg in script {
        let outs = lead_agent::engine::handle_inbound(&cfg, &mut leads, "971500000000", msg, None);
        assert!(!outs.is_empty(), "no reply to {msg:?}");
        last_stage = leads.values().next().map(|l: &Lead| l.stage);
    }
    let lead = leads.values().next().unwrap();
    assert!(matches!(last_stage, Some(lead_agent::models::Stage::HandedOff)));
    assert_eq!(lead.budget_aed, Some(1_200_000));
    assert_eq!(lead.viewing_slot.as_deref(), Some("tomorrow 11:00 AM"));
}

#[test]
fn escalation_and_language_detection() {
    let cfg = TenantConfig {
        business_name: "B".to_string(),
        agent_name: "A".to_string(),
        display_phone: "1".to_string(),
        broker_phone: "1".to_string(),
        min_budget_aed: 1_000_000,
        min_rent_monthly_aed: 8_000,
        max_timeline_months: 6,
    };
    let mut leads = HashMap::new();
    let outs = lead_agent::engine::handle_inbound(
        &cfg,
        &mut leads,
        "971509990011",
        "Здравствуйте, мне нужен живой менеджер",
        None,
    );
    assert!(outs.iter().any(|o| o.to_broker));
    let lead = leads.values().next().unwrap();
    assert!(matches!(lead.stage, lead_agent::models::Stage::Escalated));
    assert_eq!(lead.lang, lead_agent::models::Lang::Ru);
}
