use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};

use crate::engine;
use crate::llm::LLMExtractor;
use crate::models::{Leads, Stage, TenantConfig};
use crate::store;
use crate::whatsapp::WhatsAppSender;

pub const DEFAULT_VERIFY_TOKEN: &str = "vibe-demo-token";
pub const STORE_PATH: &str = "data/leads.json";

#[derive(Clone)]
pub struct AppState {
    pub leads: Arc<Mutex<Leads>>,
    pub configs: Arc<HashMap<String, TenantConfig>>,
    pub sender: Option<Arc<WhatsAppSender>>,
    pub llm: Option<Arc<LLMExtractor>>,
    pub verify_token: Arc<String>,
}

pub fn new_state(
    configs: HashMap<String, TenantConfig>,
    leads: Leads,
    sender: Option<Arc<WhatsAppSender>>,
    llm: Option<Arc<LLMExtractor>>,
) -> AppState {
    let verify_token = std::env::var("WHATSAPP_VERIFY_TOKEN")
        .unwrap_or_else(|_| DEFAULT_VERIFY_TOKEN.to_string());
    AppState {
        leads: Arc::new(Mutex::new(leads)),
        configs: Arc::new(configs),
        sender,
        llm,
        verify_token: Arc::new(verify_token),
    }
}

pub fn llm_from_env() -> Option<Arc<LLMExtractor>> {
    let api_key = std::env::var("LLM_API_KEY").unwrap_or_default();
    if api_key.is_empty() {
        println!("LLM_API_KEY not set — using deterministic field parsers");
        return None;
    }
    let api_base =
        std::env::var("LLM_API_BASE").unwrap_or_else(|_| "https://api.mistral.ai/v1".to_string());
    let model = std::env::var("LLM_MODEL").unwrap_or_else(|_| "mistral-small-latest".to_string());
    println!("LLM extraction enabled ({model} @ {api_base})");
    Some(Arc::new(LLMExtractor::new(api_base, api_key, model)))
}

pub fn sender_from_env() -> Option<Arc<WhatsAppSender>> {
    let token = std::env::var("WHATSAPP_TOKEN").unwrap_or_default();
    let phone_number_id = std::env::var("WHATSAPP_PHONE_NUMBER_ID").unwrap_or_default();
    if token.is_empty() || phone_number_id.is_empty() {
        println!("WHATSAPP_TOKEN / WHATSAPP_PHONE_NUMBER_ID not set — mock mode (outbound printed to stdout only)");
        return None;
    }
    println!("WhatsApp Cloud API send enabled (phone_number_id {phone_number_id})");
    Some(Arc::new(WhatsAppSender::new(token, phone_number_id)))
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/webhook", get(verify).post(receive))
        .route("/health", get(|| async { "ok" }))
        .with_state(state)
}

pub async fn run() {
    let configs = store::load_configs("brokers.json");
    if configs.is_empty() {
        eprintln!("No broker configs found in brokers.json");
        std::process::exit(1);
    }
    let leads = store::load_leads(STORE_PATH);
    println!(
        "Loaded {} broker config(s), {} stored lead(s)",
        configs.len(),
        leads.len()
    );
    for cfg in configs.values() {
        println!(
            "  broker +{} ({}, agent {})",
            cfg.display_phone, cfg.business_name, cfg.agent_name
        );
    }
    let sender = sender_from_env();
    let llm = llm_from_env();
    let router = build_router(new_state(configs, leads, sender, llm));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:8080")
        .await
        .expect("failed to bind 127.0.0.1:8080");
    println!("Listening on http://127.0.0.1:8080/webhook");
    axum::serve(listener, router).await.unwrap();
}

async fn verify(
    State(app): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> String {
    if params.get("hub.mode").map(String::as_str) == Some("subscribe")
        && params.get("hub.verify_token").map(String::as_str) == Some(app.verify_token.as_str())
    {
        params.get("hub.challenge").cloned().unwrap_or_default()
    } else {
        "forbidden".to_string()
    }
}

pub fn extract_messages(v: &serde_json::Value) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let Some(entries) = v["entry"].as_array() else {
        return out;
    };
    for entry in entries {
        let Some(changes) = entry["changes"].as_array() else {
            continue;
        };
        for change in changes {
            let value = &change["value"];
            let Some(messages) = value["messages"].as_array() else {
                continue;
            };
            let broker_phone = value["metadata"]["display_phone_number"]
                .as_str()
                .unwrap_or("")
                .to_string();
            for m in messages {
                let Some(from) = m["from"].as_str() else {
                    continue;
                };
                let text = m["text"]["body"]
                    .as_str()
                    .unwrap_or("[media message]")
                    .to_string();
                out.push((broker_phone.clone(), from.to_string(), text));
            }
        }
    }
    out
}

async fn receive(State(app): State<AppState>, Json(v): Json<serde_json::Value>) -> &'static str {
    for (broker_phone, from, text) in extract_messages(&v) {
        let Some(cfg) = app.configs.get(&broker_phone).cloned() else {
            eprintln!("⚠️ Message for unknown broker number +{broker_phone}");
            continue;
        };
        println!();
        println!("← IN  lead=+{from} broker=+{broker_phone} text={text:?}");
        let mut hint = None;
        if let Some(llm) = &app.llm {
            let stage = {
                let leads = app.leads.lock().unwrap();
                leads
                    .get(&engine::lead_key(&cfg, &from))
                    .map(|l| l.stage)
            };
            if !matches!(stage, Some(Stage::HandedOff) | Some(Stage::Escalated)) {
                let stage_name = stage
                    .map(|s| format!("{s:?}"))
                    .unwrap_or_else(|| "New".to_string());
                match llm.extract(&stage_name, &text).await {
                    Ok(u) => hint = Some(u),
                    Err(e) => eprintln!("LLM extraction failed, falling back to heuristics: {e}"),
                }
            }
        }
        let outs = {
            let mut leads = app.leads.lock().unwrap();
            let outs = engine::handle_inbound(&cfg, &mut leads, &from, &text, hint.as_ref());
            store::save_leads(STORE_PATH, &leads);
            outs
        };
        for o in outs {
            if o.to_broker {
                println!("📣 BROKER +{}:\n{}", o.to, o.body);
            } else {
                println!("→ OUT lead=+{} {:?}", o.to, o.body);
            }
            if let Some(sender) = &app.sender {
                match sender.send_text(&o.to, &o.body).await {
                    Ok(()) => println!("✓ sent to +{}", o.to),
                    Err(e) => eprintln!("✗ send to +{} failed: {e}", o.to),
                }
            }
        }
    }
    "EVENT_RECEIVED"
}
