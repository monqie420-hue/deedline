use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::models::{Leads, TenantConfig};

pub fn load_configs(path: &str) -> HashMap<String, TenantConfig> {
    let mut map = HashMap::new();
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(brokers) = v["brokers"].as_array() {
                for b in brokers {
                    if let Ok(cfg) = serde_json::from_value::<TenantConfig>(b.clone()) {
                        map.insert(cfg.display_phone.clone(), cfg);
                    }
                }
            }
        }
    }
    map
}

pub fn save_leads(path: &str, leads: &Leads) {
    if let Some(dir) = Path::new(path).parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string_pretty(leads) {
        let _ = fs::write(path, json);
    }
}

pub fn load_leads(path: &str) -> Leads {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}
