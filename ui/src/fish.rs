use std::fs;
use std::path::{Path, PathBuf};

use palia::time_period;
use palia::water_body::group_name;
use serde::Deserialize;

/// Env var to override where the UI loads the fish table from.
pub const FISH_DATA_PATH_ENV: &str = "PALIA_FISH_PATH";
pub const DEFAULT_FISH_DATA_PATH: &str = "./fish.json";
const EMBEDDED_FISH_DATA: &str = include_str!("../../fish.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
pub enum BaitKind {
    #[serde(rename = "None")]
    None,
    #[serde(rename = "Worm")]
    Worm,
    #[serde(rename = "GlowWorm")]
    GlowWorm,
}

impl BaitKind {
    pub const ALL: [BaitKind; 3] = [Self::None, Self::Worm, Self::GlowWorm];

    pub fn title(self) -> &'static str {
        match self {
            Self::None => "No Bait",
            Self::Worm => "Worms",
            Self::GlowWorm => "Glow Worms",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct FishEntry {
    pub name: String,
    #[serde(default)]
    pub rarity: Option<String>,
    #[serde(default)]
    pub baits: Vec<BaitKind>,
    #[serde(default)]
    pub zones: Vec<String>,
    #[serde(default)]
    pub time_periods: Vec<String>,
}

impl FishEntry {
    pub fn available_at(&self, period: &str) -> bool {
        self.time_periods.is_empty()
            || self
                .time_periods
                .iter()
                .any(|candidate| candidate.eq_ignore_ascii_case(period))
    }

    /// Next listed time period that is not active right now, with the real-time
    /// wait in whole minutes. `None` when the fish is available now or its
    /// periods are unknown.
    pub fn next_period(&self, hour: u32, minute: u32) -> Option<(&'static str, u32)> {
        if self.available_at(time_period(hour)) {
            return None;
        }
        let now = hour * 60 + minute;
        self.time_periods
            .iter()
            .filter_map(|period| {
                let (label, start_hour) = PERIOD_START_HOURS
                    .iter()
                    .find(|(label, _)| label.eq_ignore_ascii_case(period))?;
                let start_minutes = start_hour * 60;
                let game_minutes = (start_minutes + 24 * 60 - now) % (24 * 60);
                // One real hour is one in-game day, so one real minute is 24
                // in-game minutes.
                (game_minutes > 0).then_some((*label, game_minutes.div_ceil(24).max(1)))
            })
            .min_by_key(|(_, minutes)| *minutes)
    }
}

/// Start hour of each in-game time period, used to work out the next window.
const PERIOD_START_HOURS: [(&str, u32); 4] =
    [("Morning", 3), ("Day", 6), ("Evening", 18), ("Night", 21)];

/// Rarity ordering, highest first.
pub fn rarity_rank(rarity: Option<&str>) -> u8 {
    let rarity = rarity.unwrap_or_default();
    if rarity.eq_ignore_ascii_case("legendary") {
        5
    } else if rarity.eq_ignore_ascii_case("epic") {
        4
    } else if rarity.eq_ignore_ascii_case("rare") {
        3
    } else if rarity.eq_ignore_ascii_case("uncommon") {
        2
    } else if rarity.eq_ignore_ascii_case("common") {
        1
    } else {
        0
    }
}

/// Fish availability table, loaded from `fish.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct FishCatalog {
    #[serde(default)]
    fish: Vec<FishEntry>,
}

impl Default for FishCatalog {
    fn default() -> Self {
        Self::from_json(EMBEDDED_FISH_DATA).expect("embedded fish.json is valid")
    }
}

impl FishCatalog {
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    pub fn load(path: impl AsRef<Path>) -> Result<Self, String> {
        let path = path.as_ref();
        let json = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::from_json(&json).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Fish available in the water-body group, split into the `BaitKind::ALL`
    /// order: no bait, worms, glow worms. Each group is sorted by rarity, then
    /// name.
    pub fn for_zone(&self, water_body: Option<&str>) -> [Vec<&FishEntry>; 3] {
        let Some(id) = water_body else {
            return std::array::from_fn(|_| Vec::new());
        };
        let zone = group_name(id);
        let mut groups: [Vec<&FishEntry>; 3] = std::array::from_fn(|i| {
            let bait = BaitKind::ALL[i];
            self.fish
                .iter()
                .filter(|fish| fish.baits.contains(&bait) && fish.zones.iter().any(|z| z == zone))
                .collect()
        });
        for group in &mut groups {
            group.sort_by(|a, b| {
                rarity_rank(b.rarity.as_deref())
                    .cmp(&rarity_rank(a.rarity.as_deref()))
                    .then_with(|| a.name.cmp(&b.name))
            });
        }
        groups
    }

    /// Rarity of the named fish, if the catalog knows it. Log lines only carry
    /// display names, so this is how they pick up rarity colours.
    pub fn rarity_of(&self, name: &str) -> Option<&str> {
        self.fish
            .iter()
            .find(|entry| entry.name == name)
            .and_then(|entry| entry.rarity.as_deref())
    }
}

pub fn default_path() -> PathBuf {
    std::env::var_os(FISH_DATA_PATH_ENV)
        .map_or_else(|| DEFAULT_FISH_DATA_PATH.into(), PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_catalog_parses_and_covers_every_zone() {
        let catalog = FishCatalog::default();
        for water_body in [
            "DA_Fishing_Water_Village_Pond",
            "DA_Fishing_Water_Village_Lake",
            "DA_Fishing_Water_Village_River",
            "DA_Fishing_Water_AZ1_Cave",
            "DA_Fishing_Water_AZ1_Ocean",
            "DA_Fishing_Water_AZ1_River",
            "DA_Fishing_Water_AZ2_Pond",
            "DA_Fishing_Water_AZ2_Bay",
            "DA_Fishing_Water_AZ3_RiverPond",
            "DA_Fishing_Water_AZ3_LakeBay",
        ] {
            let groups = catalog.for_zone(Some(water_body));
            assert!(
                groups.iter().any(|group| !group.is_empty()),
                "{water_body} has no fish"
            );
        }
    }

    #[test]
    fn filters_by_zone_and_bait() {
        let catalog = FishCatalog::from_json(
            r#"{
                "fish": [
                    {"name": "Pond Floater", "baits": ["None"], "zones": ["Ponds"]},
                    {"name": "Pond Glower", "baits": ["GlowWorm"], "zones": ["Ponds"]},
                    {"name": "River Wormer", "baits": ["Worm", "GlowWorm"], "zones": ["Kilima Rivers"]}
                ]
            }"#,
        )
        .unwrap();

        let ponds = catalog.for_zone(Some("DA_Fishing_Water_Village_Pond_SQ"));
        let names: Vec<Vec<&str>> = ponds
            .iter()
            .map(|group| group.iter().map(|fish| fish.name.as_str()).collect())
            .collect();
        assert_eq!(
            names,
            vec![vec!["Pond Floater"], vec![], vec!["Pond Glower"]]
        );

        let rivers = catalog.for_zone(Some("DA_Fishing_Water_Village_River"));
        assert!(rivers[0].is_empty());
        assert_eq!(rivers[1][0].name, "River Wormer");
        assert_eq!(rivers[2][0].name, "River Wormer");
    }

    #[test]
    fn sorts_each_bait_group_by_rarity_then_name() {
        let catalog = FishCatalog::from_json(
            r#"{
                "fish": [
                    {"name": "Common B", "rarity": "Common", "baits": ["None"], "zones": ["Ponds"]},
                    {"name": "Legend", "rarity": "Legendary", "baits": ["None"], "zones": ["Ponds"]},
                    {"name": "Rare", "rarity": "Rare", "baits": ["None"], "zones": ["Ponds"]},
                    {"name": "Common A", "rarity": "Common", "baits": ["None"], "zones": ["Ponds"]}
                ]
            }"#,
        )
        .unwrap();

        let ponds = catalog.for_zone(Some("DA_Fishing_Water_Village_Pond"));
        let names: Vec<&str> = ponds[0].iter().map(|fish| fish.name.as_str()).collect();
        assert_eq!(names, ["Legend", "Rare", "Common A", "Common B"]);
    }

    #[test]
    fn next_period_reports_realtime_minutes() {
        let fish = FishEntry {
            name: "Night Owl".to_string(),
            rarity: None,
            baits: vec![],
            zones: vec![],
            time_periods: vec!["Night".to_string()],
        };

        // 15:00 game time is six in-game hours before Night, and one real hour
        // is a full game day, so Night starts in 15 real minutes.
        assert_eq!(fish.next_period(15, 0), Some(("Night", 15)));
        assert_eq!(fish.next_period(18, 0), Some(("Night", 8)));
        assert_eq!(fish.next_period(21, 0), None);
    }

    #[test]
    fn legendary_outranks_every_other_rarity() {
        assert!(rarity_rank(Some("Legendary")) > rarity_rank(Some("Epic")));
        assert!(rarity_rank(Some("Epic")) > rarity_rank(Some("Rare")));
        assert!(rarity_rank(Some("Rare")) > rarity_rank(Some("Uncommon")));
        assert!(rarity_rank(Some("Uncommon")) > rarity_rank(Some("Common")));
        assert!(rarity_rank(Some("Common")) > rarity_rank(None));
    }

    #[test]
    fn unknown_or_missing_zone_has_no_fish() {
        let catalog = FishCatalog::default();
        for groups in [
            catalog.for_zone(None),
            catalog.for_zone(Some("WaterBody.Default")),
        ] {
            assert!(groups.iter().all(Vec::is_empty));
        }
    }
}
