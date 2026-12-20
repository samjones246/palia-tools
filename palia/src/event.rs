use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::{Inventory, InventoryKind, water_body::group_name};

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
    Status(FishingStatus),
}

/// Current fishing location, or None when the player is not fishing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FishingStatus {
    /// Raw `DA_Fishing_Water_*` asset ID.
    pub water_body_name: Option<String>,
}

/// Debounces raw water-body observations into status events. Casts briefly
/// clear the active water body, so a missing location is only reported after
/// a grace period.
#[derive(Debug, Default)]
pub struct FishingStatusTracker {
    reported: Option<String>,
    clear_since: Option<Instant>,
}

impl FishingStatusTracker {
    /// How long the location may stay missing before reporting "Not Fishing".
    pub const NOT_FISHING_GRACE: Duration = Duration::from_secs(60);

    /// Feeds the observed water body and returns a status event when the
    /// reported location changes, or when the not-fishing grace expires.
    pub fn update(&mut self, observed: Option<&str>, now: Instant) -> Option<FishingStatus> {
        match observed {
            Some(water_body) => {
                self.clear_since = None;
                if self.reported.as_deref() == Some(water_body) {
                    return None;
                }
                self.reported = Some(water_body.to_string());
                Some(self.status())
            }
            None => {
                self.reported.as_ref()?;
                let since = *self.clear_since.get_or_insert(now);
                if now.duration_since(since) < Self::NOT_FISHING_GRACE {
                    return None;
                }
                self.reported = None;
                self.clear_since = None;
                Some(self.status())
            }
        }
    }

    /// The last reported status, for resending to a late-connected UI.
    pub fn status(&self) -> FishingStatus {
        FishingStatus {
            water_body_name: self.reported.clone(),
        }
    }

    pub fn reported(&self) -> Option<&str> {
        self.reported.as_deref()
    }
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
            "↳ {}× {}{}",
            self.quantity,
            self.item_name,
            if self.is_starred { " ★" } else { "" },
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
    /// Outcome glyph: `✗` when the fish escaped, `★` for a starred catch, and
    /// a blank otherwise.
    pub fn outcome_marker(&self) -> &'static str {
        if !self.is_success {
            "✗"
        } else if self.is_starred {
            "★"
        } else {
            " "
        }
    }

    /// Water-body group name, or "Unknown".
    pub fn zone_label(&self) -> &str {
        self.water_body_name
            .as_deref()
            .map_or("Unknown", group_name)
    }

    /// Bait as shown in the log: "Worm", "Glow Worm", or "No bait".
    pub fn bait_label(&self) -> &str {
        match self.bait.as_deref() {
            Some("Worm") => "Worm",
            Some("GlowWorm") => "Glow Worm",
            Some(other) => other,
            None => "No bait",
        }
    }

    /// Single-line console rendering: `05:18  ★ Mirror Carp · Ponds · Worm`.
    pub fn describe(&self) -> String {
        let (h, m) = self.game_time;
        format!(
            "{h:02}:{m:02}  {} {} · {} · {}",
            self.outcome_marker(),
            self.fish_name.as_deref().unwrap_or("Unknown"),
            self.zone_label(),
            self.bait_label(),
        )
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Storage {
    Update(InventoryKind, Inventory),
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn catch_description_uses_water_body_group_name() {
        let catch = Catch {
            real_time_ms: 0,
            game_time: (12, 0),
            time_period: Some("Day".to_string()),
            character_name: None,
            fish_name: Some("Bahari Pike".to_string()),
            is_starred: false,
            water_body_name: Some("DA_Fishing_Water_AZ1_River".to_string()),
            bait: Some("Worm".to_string()),
            is_success: true,
            extra_loot: vec![],
        };

        let line = catch.describe();
        assert!(line.contains("· Bahari Rivers"), "{line}");
        assert!(!line.contains("DA_Fishing_Water"), "{line}");
        assert_eq!(line, "12:00    Bahari Pike · Bahari Rivers · Worm");
    }

    #[test]
    fn catch_description_marks_escapes_and_stars() {
        let mut catch = Catch {
            real_time_ms: 0,
            game_time: (21, 45),
            time_period: Some("Night".to_string()),
            character_name: None,
            fish_name: Some("Mottled Gobi".to_string()),
            is_starred: false,
            water_body_name: Some("DA_Fishing_Water_Village_Pond".to_string()),
            bait: Some("GlowWorm".to_string()),
            is_success: false,
            extra_loot: vec![],
        };
        assert_eq!(
            catch.describe(),
            "21:45  ✗ Mottled Gobi · Ponds · Glow Worm"
        );

        catch.is_success = true;
        catch.is_starred = true;
        catch.bait = None;
        assert_eq!(catch.describe(), "21:45  ★ Mottled Gobi · Ponds · No bait");
    }

    #[test]
    fn extra_loot_describes_quantity_and_star() {
        let loot = ExtraLoot {
            item_name: "Coin".to_string(),
            is_starred: true,
            quantity: 2,
        };
        assert_eq!(loot.describe(), "↳ 2× Coin ★");
    }

    #[test]
    fn status_tracker_holds_location_between_casts() {
        let mut tracker = FishingStatusTracker::default();
        let start = Instant::now();
        let river = Some("DA_Fishing_Water_AZ1_River");

        assert_eq!(
            tracker.update(river, start),
            Some(FishingStatus {
                water_body_name: river.map(str::to_string),
            })
        );
        assert_eq!(tracker.update(river, start + Duration::from_secs(1)), None);

        // A cast ending clears the observed location briefly; don't report yet.
        assert_eq!(tracker.update(None, start + Duration::from_secs(2)), None);
        assert_eq!(tracker.update(None, start + Duration::from_secs(3)), None);
        // Recasting at the same spot keeps the reported location.
        assert_eq!(tracker.update(river, start + Duration::from_secs(4)), None);
        assert_eq!(tracker.reported(), river);

        // Actually stopping fishing clears it after the grace period.
        assert_eq!(tracker.update(None, start + Duration::from_secs(5)), None);
        let clear_at = start + Duration::from_secs(5) + FishingStatusTracker::NOT_FISHING_GRACE;
        assert_eq!(
            tracker.update(None, clear_at - Duration::from_millis(1)),
            None
        );
        assert_eq!(
            tracker.update(None, clear_at),
            Some(FishingStatus {
                water_body_name: None,
            })
        );
        assert_eq!(tracker.reported(), None);
    }

    #[test]
    fn status_tracker_reports_new_location_immediately() {
        let mut tracker = FishingStatusTracker::default();
        let start = Instant::now();

        assert!(
            tracker
                .update(Some("DA_Fishing_Water_AZ1_River"), start)
                .is_some()
        );
        assert_eq!(
            tracker.update(
                Some("DA_Fishing_Water_AZ2_Bay"),
                start + Duration::from_secs(1)
            ),
            Some(FishingStatus {
                water_body_name: Some("DA_Fishing_Water_AZ2_Bay".to_string()),
            })
        );
    }
}
