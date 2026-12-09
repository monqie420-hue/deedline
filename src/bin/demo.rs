use lead_agent::engine;
use lead_agent::models::{Leads, TenantConfig};

fn config() -> TenantConfig {
    TenantConfig {
        business_name: "Marina Horizons Realty".to_string(),
        agent_name: "Amira".to_string(),
        display_phone: "971561234567".to_string(),
        broker_phone: "971561234567".to_string(),
        min_budget_aed: 1_000_000,
        min_rent_monthly_aed: 8_000,
        max_timeline_months: 6,
    }
}

fn conversation(
    title: &str,
    phone: &str,
    cfg: &TenantConfig,
    leads: &mut Leads,
    script: &[&str],
) {
    println!("\n════════════════════════════════════════════════");
    println!("{title}");
    println!("════════════════════════════════════════════════");
    for msg in script {
        println!();
        println!("Lead  : {msg}");
        let outs = engine::handle_inbound(cfg, leads, phone, msg, None);
        for o in outs {
            if o.to_broker {
                println!();
                println!("📣 BROKER +{}:\n{}", o.to, o.body);
            } else {
                println!("Agent : {}", o.body);
            }
        }
    }
}

fn main() {
    let cfg = config();
    let mut leads = Leads::new();

    conversation(
        "Persona 1 — Elena · Russian buyer · hot lead, full flow to booking",
        "971501112233",
        &cfg,
        &mut leads,
        &[
            "Здравствуйте! Хочу посмотреть варианты в Dubai Marina",
            "Купить",
            "До 1.5 млн дирхам",
            "Dubai Marina и JVC",
            "3 месяца",
            "Ипотека уже одобрена",
            "Елена",
            "Завтра в 11:00 удобно",
        ],
    );

    conversation(
        "Persona 2 — Omar · English renter · financing step skipped",
        "971504445566",
        &cfg,
        &mut leads,
        &[
            "Hi, I saw your listing for Marina Gate",
            "rent",
            "8000 per month",
            "Dubai Marina",
            "next month",
            "Omar",
            "today evening works",
        ],
    );

    conversation(
        "Persona 3 — Sarah · English · 'just looking' → nurture path",
        "971507778899",
        &cfg,
        &mut leads,
        &[
            "Hi there",
            "buy",
            "around 500k",
            "JVC",
            "just looking around for now",
            "Actually, do you have any 2BR options under 600k?",
        ],
    );

    conversation(
        "Persona 4 — Leo · asks for a human → instant escalation",
        "971509990011",
        &cfg,
        &mut leads,
        &["Oi! I saw your listing — can I speak to a human agent right now?"],
    );

    conversation(
        "Persona 5 — Elena follows up after handoff → relayed to broker",
        "971501112233",
        &cfg,
        &mut leads,
        &["Can you send me the floor plan for the Marina one?"],
    );

    println!("\nDone. {} lead(s) in store.", leads.len());
}
