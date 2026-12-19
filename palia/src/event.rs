use chrono::TimeZone;
use serde::{Deserialize, Serialize};

use crate::{Inventory, InventoryKind};

pub const UI_ADDR_ENV: &str = "PALIA_UI_ADDR";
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

/// Current player character info.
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
    Update(InventoryKind, Inventory),
}
