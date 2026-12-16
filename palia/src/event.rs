use serde::{Deserialize, Serialize};

use crate::Inventory;

/// Env var both binaries use to override the event socket address.
pub const UI_ADDR_ENV: &str = "PALIA_UI_ADDR";
/// Default address: the UI listens here and the reader connects.
pub const DEFAULT_UI_ADDR: &str = "127.0.0.1:7878";

pub fn ui_addr() -> String {
    std::env::var(UI_ADDR_ENV).unwrap_or_else(|_| DEFAULT_UI_ADDR.to_string())
}

#[derive(Serialize, Deserialize)]
pub enum PaliaEvent {
    Fishing(Fishing),
    Storage(Storage),
}

#[derive(Serialize, Deserialize)]
pub enum Fishing {
    Catch(Catch),
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Catch {
    pub real_time_ms: i64,
    pub game_time: (i32, i32),
    pub fish_name: String,
    pub is_starred: bool,
    pub water_body_name: String,
    pub is_success: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Storage {
    Update(Inventory),
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[test]
    fn storage_event_wire_shape() {
        let inv = Inventory::from(HashMap::from([("Carrot".to_string(), (3, 1))]));
        let ev = PaliaEvent::Storage(Storage::Update(inv));
        let json = serde_json::to_string(&ev).unwrap();
        assert_eq!(json, r#"{"Storage":{"Update":{"Carrot":[3,1]}}}"#);
        let _: PaliaEvent = serde_json::from_str(&json).unwrap();
    }
}
