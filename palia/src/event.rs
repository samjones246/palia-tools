use chrono::TimeZone;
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
    Character(Character),
}

/// Current player character info. `name` is None while the game does not
/// expose a resolvable character name (e.g. during loading or character select).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Character {
    pub name: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub enum Fishing {
    Catch(Catch),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtraLoot {
    /// Display name when available, otherwise the asset name.
    pub item_name: String,
    pub is_starred: bool,
    pub quantity: i32,
}

impl ExtraLoot {
    pub fn describe(&self) -> String {
        format!(
            "extra loot: {}x {}{}",
            self.quantity,
            self.item_name,
            if self.is_starred { " *" } else { "" },
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Catch {
    pub real_time_ms: i64,
    pub game_time: (u32, u32),
    pub time_period: Option<String>,
    /// In-game character name; None when it could not be resolved.
    pub character_name: Option<String>,
    /// Display name when available, otherwise the asset name.
    pub fish_name: Option<String>,
    pub is_starred: bool,
    pub water_body_name: Option<String>,
    pub bait: Option<String>,
    pub is_success: bool,
    pub extra_loot: Vec<ExtraLoot>,
}

impl Catch {
    pub fn describe(&self) -> String {
        let (h, m) = self.game_time;
        format!(
            "[{}][{:02}:{:02}/{}] {}: {}{}from {}, bait: {}",
            chrono::Utc
                .timestamp_millis_opt(self.real_time_ms)
                .map(|dt| dt.format("%Y-%m-%d %H:%M:%S"))
                .unwrap(),
            h,
            m,
            self.time_period.as_deref().unwrap_or("Unknown"),
            if self.is_success {
                "Success"
            } else {
                "Failure"
            },
            self.fish_name.as_deref().unwrap_or("Unknown"),
            if self.is_starred { " * " } else { " " },
            self.water_body_name.as_deref().unwrap_or("Unknown"),
            self.bait.as_deref().unwrap_or("None"),
        )
    }

    /// Lines printed by the reader for one catch: the catch itself followed
    /// by one indented line per extra loot item.
    pub fn log_lines(&self) -> Vec<String> {
        let mut lines = vec![self.describe()];
        lines.extend(
            self.extra_loot
                .iter()
                .map(|loot| format!(" - {}", loot.describe())),
        );
        lines
    }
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
        let inv = Inventory::from(HashMap::from([(
            crate::Item::new("Carrot", Some("Carrot".to_string())),
            (3, 1),
        )]));
        let ev = PaliaEvent::Storage(Storage::Update(inv));
        let json = serde_json::to_string(&ev).unwrap();
        assert_eq!(
            json,
            r#"{"Storage":{"Update":{"Carrot":{"display_name":"Carrot","unstarred":3,"starred":1}}}}"#
        );
        let parsed: PaliaEvent = serde_json::from_str(&json).unwrap();
        match parsed {
            PaliaEvent::Storage(Storage::Update(inv)) => {
                let entries: Vec<_> = inv.entries().collect();
                assert_eq!(entries.len(), 1);
                assert_eq!(entries[0].0.asset_name, "Carrot");
                assert_eq!(entries[0].0.display_name.as_deref(), Some("Carrot"));
                assert_eq!(*entries[0].1, (3, 1));
            }
            _ => panic!("unexpected event"),
        }
    }

    #[test]
    fn storage_event_omits_missing_display_name() {
        let inv = Inventory::from(HashMap::from([(crate::Item::new("Carrot", None), (3, 1))]));
        let ev = PaliaEvent::Storage(Storage::Update(inv));
        let json = serde_json::to_string(&ev).unwrap();
        assert_eq!(
            json,
            r#"{"Storage":{"Update":{"Carrot":{"unstarred":3,"starred":1}}}}"#
        );
        let _: PaliaEvent = serde_json::from_str(&json).unwrap();
    }

    #[test]
    fn character_event_wire_shape() {
        let ev = PaliaEvent::Character(Character {
            name: Some("Samjo".to_string()),
        });
        let json = serde_json::to_string(&ev).unwrap();
        assert_eq!(json, r#"{"Character":{"name":"Samjo"}}"#);
        match serde_json::from_str::<PaliaEvent>(&json).unwrap() {
            PaliaEvent::Character(character) => {
                assert_eq!(character.name.as_deref(), Some("Samjo"));
            }
            _ => panic!("unexpected event"),
        }

        let cleared = PaliaEvent::Character(Character { name: None });
        assert_eq!(
            serde_json::to_string(&cleared).unwrap(),
            r#"{"Character":{"name":null}}"#
        );
    }

    #[test]
    fn catch_describe_matches_reader_output() {
        let catch = Catch {
            real_time_ms: 0,
            game_time: (6, 5),
            time_period: Some("Morning".to_string()),
            character_name: Some("Samjo".to_string()),
            fish_name: Some("Carp".to_string()),
            is_starred: true,
            water_body_name: Some("WaterBody.Default".to_string()),
            bait: Some("Worm".to_string()),
            is_success: true,
            extra_loot: vec![ExtraLoot {
                item_name: "Coin".to_string(),
                is_starred: false,
                quantity: 3,
            }],
        };

        assert_eq!(
            catch.log_lines(),
            [
                "[1970-01-01 00:00:00][06:05/Morning] Success: Carp * from WaterBody.Default, bait: Worm",
                " - extra loot: 3x Coin",
            ]
        );
    }

    #[test]
    fn catch_event_wire_shape() {
        let catch = Catch {
            real_time_ms: 123,
            game_time: (7, 30),
            time_period: None,
            character_name: None,
            fish_name: None,
            is_starred: false,
            water_body_name: None,
            bait: None,
            is_success: false,
            extra_loot: vec![],
        };
        let ev = PaliaEvent::Fishing(Fishing::Catch(catch));
        let json = serde_json::to_string(&ev).unwrap();
        assert_eq!(
            json,
            r#"{"Fishing":{"Catch":{"real_time_ms":123,"game_time":[7,30],"time_period":null,"character_name":null,"fish_name":null,"is_starred":false,"water_body_name":null,"bait":null,"is_success":false,"extra_loot":[]}}}"#
        );
        let _: PaliaEvent = serde_json::from_str(&json).unwrap();
    }
}
