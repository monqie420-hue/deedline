use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Lang {
    En,
    Ru,
    Ar,
}

impl Lang {
    pub fn code(&self) -> &'static str {
        match self {
            Lang::En => "EN",
            Lang::Ru => "RU",
            Lang::Ar => "AR",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Intent {
    Buy,
    Rent,
}

impl Intent {
    pub fn label(&self) -> &'static str {
        match self {
            Intent::Buy => "Buy",
            Intent::Rent => "Rent",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Financing {
    Cash,
    Mortgage,
    Unspecified,
}

impl Financing {
    pub fn label(&self) -> &'static str {
        match self {
            Financing::Cash => "Cash",
            Financing::Mortgage => "Mortgage",
            Financing::Unspecified => "Unspecified",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Stage {
    New,
    Intent,
    Budget,
    Area,
    Timeline,
    Financing,
    Name,
    Booking,
    HandedOff,
    Nurture,
    Escalated,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Lead {
    pub phone: String,
    pub name: Option<String>,
    pub lang: Lang,
    pub stage: Stage,
    pub intent: Option<Intent>,
    pub budget_aed: Option<u64>,
    pub area: Option<String>,
    pub timeline_months: Option<u32>,
    pub financing: Option<Financing>,
    pub viewing_slot: Option<String>,
    pub misses: u32,
}

impl Lead {
    pub fn new(phone: &str, lang: Lang) -> Self {
        Lead {
            phone: phone.to_string(),
            name: None,
            lang,
            stage: Stage::New,
            intent: None,
            budget_aed: None,
            area: None,
            timeline_months: None,
            financing: None,
            viewing_slot: None,
            misses: 0,
        }
    }
}

pub type Leads = HashMap<String, Lead>;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TenantConfig {
    pub business_name: String,
    pub agent_name: String,
    pub display_phone: String,
    pub broker_phone: String,
    pub min_budget_aed: u64,
    pub min_rent_monthly_aed: u64,
    pub max_timeline_months: u32,
}

#[derive(Clone, Debug)]
pub struct Outbound {
    pub to: String,
    pub body: String,
    pub to_broker: bool,
}
