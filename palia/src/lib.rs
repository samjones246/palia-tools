use std::collections::HashMap;

use serde::{Deserialize, Serialize};

pub mod event;
pub mod water_body;

/// Asset names of the two bait items tracked by the fishing pane.
pub const ITEM_WORM: &str = "Bug_Worm";
pub const ITEM_GLOW_WORM: &str = "Bug_Glow_Worm";

pub fn game_clock(t: f32) -> (u32, u32) {
    let minutes = (t.rem_euclid(1.0) * 24.0 * 60.0).floor() as u32 % (24 * 60);
    (minutes / 60, minutes % 60)
}

/// Converts a real Unix timestamp to Palia time.
///
/// Each real hour is one full in-game day, so `HH:00` real time is `00:00`
/// game time.
pub fn game_clock_from_unix(seconds: u64) -> (u32, u32) {
    game_clock((seconds % 3600) as f32 / 3600.0)
}

pub fn time_period(hour: u32) -> &'static str {
    match hour {
        3..=5 => "Morning",
        6..=17 => "Day",
        18..=20 => "Evening",
        _ => "Night",
    }
}

/// Item category from the game's `EItemCategory`, stored on
/// `UVAL_ItemTypeDefinitionAsset.Category`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ItemCategory {
    Consumable,
    Material,
    Equipment,
    Customization,
    Vegetable,
    Fruit,
    Fish,
    Meat,
    Spice,
    Ingredient,
    Storage,
    Tool,
    Crafter,
    Junk,
    Book,
    Fertilizer,
    Bug,
    Seed,
    Product,
    Crop,
    Gatherable,
    Wallpaper,
    FloorTiling,
    ExteriorWallpaper,
    Quest,
    Instrument,
    Sticker,
    Nameplate,
    Artifact,
    Currency,
    Animal,
    Tint,
    Treat,
    ProfileIcon,
    Spell,
    Title,
    SpellKit,
    CombatBoost,
    CombatGear,
    MaterialPack,
}

impl ItemCategory {
    /// Human-readable label, e.g. `FloorTiling` -> "Floor Tiling".
    pub fn label(self) -> &'static str {
        match self {
            Self::Consumable => "Consumable",
            Self::Material => "Material",
            Self::Equipment => "Equipment",
            Self::Customization => "Customization",
            Self::Vegetable => "Vegetable",
            Self::Fruit => "Fruit",
            Self::Fish => "Fish",
            Self::Meat => "Meat",
            Self::Spice => "Spice",
            Self::Ingredient => "Ingredient",
            Self::Storage => "Storage",
            Self::Tool => "Tool",
            Self::Crafter => "Crafter",
            Self::Junk => "Junk",
            Self::Book => "Book",
            Self::Fertilizer => "Fertilizer",
            Self::Bug => "Bug",
            Self::Seed => "Seed",
            Self::Product => "Product",
            Self::Crop => "Crop",
            Self::Gatherable => "Gatherable",
            Self::Wallpaper => "Wallpaper",
            Self::FloorTiling => "Floor Tiling",
            Self::ExteriorWallpaper => "Exterior Wallpaper",
            Self::Quest => "Quest",
            Self::Instrument => "Instrument",
            Self::Sticker => "Sticker",
            Self::Nameplate => "Nameplate",
            Self::Artifact => "Artifact",
            Self::Currency => "Currency",
            Self::Animal => "Animal",
            Self::Tint => "Tint",
            Self::Treat => "Treat",
            Self::ProfileIcon => "Profile Icon",
            Self::Spell => "Spell",
            Self::Title => "Title",
            Self::SpellKit => "Spell Kit",
            Self::CombatBoost => "Combat Boost",
            Self::CombatGear => "Combat Gear",
            Self::MaterialPack => "Material Pack",
        }
    }
}

impl std::fmt::Display for ItemCategory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

/// Item storage category from the game's `EItemStorageCategory`, stored in
/// `UVAL_ItemTypeDefinitionAsset.CanStore`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ItemStorageCategory {
    Alchemy,
    All,
    Bugs,
    Cooking,
    Crops,
    Decor,
    Equipment,
    Fish,
    Gatherable,
    Growables,
    Knicknacks,
    Lights,
    Materials,
    Plushes,
    Products,
    Seeds,
    Sittables,
    Sorted,
    Surfaces,
    Tints,
    Treats,
}

impl ItemStorageCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::Alchemy => "Alchemy",
            Self::All => "All",
            Self::Bugs => "Bugs",
            Self::Cooking => "Cooking",
            Self::Crops => "Crops",
            Self::Decor => "Decor",
            Self::Equipment => "Equipment",
            Self::Fish => "Fish",
            Self::Gatherable => "Gatherable",
            Self::Growables => "Growables",
            Self::Knicknacks => "Knicknacks",
            Self::Lights => "Lights",
            Self::Materials => "Materials",
            Self::Plushes => "Plushes",
            Self::Products => "Products",
            Self::Seeds => "Seeds",
            Self::Sittables => "Sittables",
            Self::Sorted => "Sorted",
            Self::Surfaces => "Surfaces",
            Self::Tints => "Tints",
            Self::Treats => "Treats",
        }
    }
}

impl std::fmt::Display for ItemStorageCategory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

/// A tracked item. `asset_name` is the `DA_ItemType_`-stripped asset name and
/// is the stable identity (lookups and persisted logs); `display_name` is the
/// in-game name when it could be resolved.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub asset_name: String,
    pub display_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<ItemCategory>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub storage_categories: Vec<ItemStorageCategory>,
}

impl Item {
    pub fn new(asset_name: impl Into<String>, display_name: Option<String>) -> Self {
        Self::with_category(asset_name, display_name, None)
    }

    pub fn with_category(
        asset_name: impl Into<String>,
        display_name: Option<String>,
        category: Option<ItemCategory>,
    ) -> Self {
        Self {
            asset_name: asset_name.into(),
            display_name: display_name.filter(|name| !name.is_empty()),
            category,
            storage_categories: Vec::new(),
        }
    }

    pub fn with_storage_categories(mut self, storage_categories: Vec<ItemStorageCategory>) -> Self {
        self.storage_categories = storage_categories;
        self
    }

    /// The name to show to the user: the display name when available, otherwise
    /// the asset name.
    pub fn display_name(&self) -> &str {
        self.display_name.as_deref().unwrap_or(&self.asset_name)
    }
}

// Items are identified by asset name only, so a lookup probe without a display
// name matches the cached item.
impl PartialEq for Item {
    fn eq(&self, other: &Self) -> bool {
        self.asset_name == other.asset_name
    }
}
impl Eq for Item {}
impl std::hash::Hash for Item {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.asset_name.hash(state);
    }
}
impl std::borrow::Borrow<str> for Item {
    fn borrow(&self) -> &str {
        &self.asset_name
    }
}

#[derive(Debug, PartialEq, Eq, Hash, Deserialize, Serialize, Clone, Copy)]
pub enum InventoryKind {
    PlayerInventory,
    PrimaryStorage,
    LockboxStorage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inventory(HashMap<Item, (i32, i32)>);

#[derive(Serialize)]
struct InventoryCountsRef<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    display_name: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    category: Option<ItemCategory>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    storage_categories: &'a Vec<ItemStorageCategory>,
    unstarred: i32,
    starred: i32,
}

#[derive(Deserialize)]
struct InventoryCounts {
    #[serde(default)]
    display_name: Option<String>,
    #[serde(default)]
    category: Option<ItemCategory>,
    #[serde(default)]
    storage_categories: Vec<ItemStorageCategory>,
    unstarred: i32,
    starred: i32,
}

impl Serialize for Inventory {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (item, (unstarred, starred)) in &self.0 {
            map.serialize_entry(
                &item.asset_name,
                &InventoryCountsRef {
                    display_name: item.display_name.as_deref(),
                    category: item.category,
                    storage_categories: &item.storage_categories,
                    unstarred: *unstarred,
                    starred: *starred,
                },
            )?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Inventory {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let entries = HashMap::<String, InventoryCounts>::deserialize(deserializer)?;
        Ok(Inventory::from(
            entries
                .into_iter()
                .map(|(asset_name, counts)| {
                    (
                        Item::with_category(asset_name, counts.display_name, counts.category)
                            .with_storage_categories(counts.storage_categories),
                        (counts.unstarred, counts.starred),
                    )
                })
                .collect(),
        ))
    }
}

impl Inventory {
    pub fn from(map: HashMap<Item, (i32, i32)>) -> Self {
        Self(map)
    }
    pub fn log(&self) {
        for (item, (unstarred, starred)) in &self.0 {
            let name = item.display_name();
            match (unstarred, starred) {
                (0, 0) => continue,
                (u, 0) => println!("{name}: {u}"),
                (0, s) => println!("{name}*: {s}"),
                (u, s) => println!("{name}: {u},{s}"),
            }
        }
    }
    pub fn counts_of_asset(&self, asset_name: &str) -> (i32, i32) {
        *self.0.get(asset_name).unwrap_or(&(0, 0))
    }
    pub fn total_count_of_asset(&self, asset_name: &str) -> i32 {
        let (u, s) = self.counts_of_asset(asset_name);
        u + s
    }
    pub fn unstarred_count_of_asset(&self, asset_name: &str) -> i32 {
        self.counts_of_asset(asset_name).0
    }
    pub fn starred_count_of_asset(&self, asset_name: &str) -> i32 {
        self.counts_of_asset(asset_name).1
    }
    pub fn difference(&self, other: &Self) -> Self {
        let mut out = HashMap::new();
        let keys = self.0.keys().chain(other.0.keys());
        for item in keys {
            let (s_u, s_s) = self.counts_of_asset(&item.asset_name);
            let (o_u, o_s) = other.counts_of_asset(&item.asset_name);
            out.insert(item.clone(), (s_u - o_u, s_s - o_s));
        }

        Inventory(out)
    }
    pub fn union(&self, other: &Self) -> Self {
        let mut out = HashMap::new();
        let keys = self.0.keys().chain(other.0.keys());
        for item in keys {
            let (s_u, s_s) = self.counts_of_asset(&item.asset_name);
            let (o_u, o_s) = other.counts_of_asset(&item.asset_name);
            out.insert(item.clone(), (s_u + o_u, s_s + o_s));
        }

        Inventory(out)
    }
    pub fn entries(&self) -> impl Iterator<Item = (&Item, &(i32, i32))> {
        self.0.iter()
    }
    /// Compares items and counts, including display metadata. `PartialEq` only
    /// compares item identity (asset name) and counts.
    pub fn same_contents(&self, other: &Self) -> bool {
        if self.0.len() != other.0.len() {
            return false;
        }
        let other_by_asset: HashMap<&str, (&Item, &(i32, i32))> = other
            .0
            .iter()
            .map(|(item, counts)| (item.asset_name.as_str(), (item, counts)))
            .collect();
        self.0.iter().all(|(item, counts)| {
            other_by_asset.get(item.asset_name.as_str()).is_some_and(
                |(other_item, other_counts)| {
                    item.display_name == other_item.display_name
                        && item.category == other_item.category
                        && item.storage_categories == other_item.storage_categories
                        && counts == *other_counts
                },
            )
        })
    }
    pub fn filter(&self, pat: Option<String>) -> impl Iterator<Item = (&Item, &(i32, i32))> {
        self.0.iter().filter(move |(item, _)| {
            pat.as_ref().is_none_or(|p| {
                item.display_name()
                    .to_lowercase()
                    .contains(&p.to_lowercase())
            })
        })
    }
    pub fn dummy() -> Self {
        let mut items = HashMap::new();
        items.insert(Item::new("Mottled Gobi", None), (2, 4));
        items.insert(Item::new("Chaapa Plushie", None), (3, 7));
        items.insert(Item::new("Standard Arrow", None), (9, 15));
        items.insert(Item::new("Sapwood Plank", None), (0, 2));
        items.insert(Item::new("Carrot", None), (33, 1));
        Self(items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_hour_maps_to_full_game_day() {
        assert_eq!(game_clock_from_unix(0), (0, 0));
        assert_eq!(game_clock_from_unix(450), (3, 0));
        assert_eq!(game_clock_from_unix(900), (6, 0));
        assert_eq!(game_clock_from_unix(1800), (12, 0));
        assert_eq!(game_clock_from_unix(2700), (18, 0));
        assert_eq!(game_clock_from_unix(3150), (21, 0));
        assert_eq!(game_clock_from_unix(3599), (23, 59));
    }

    #[test]
    fn time_period_boundaries() {
        assert_eq!(time_period(2), "Night");
        assert_eq!(time_period(3), "Morning");
        assert_eq!(time_period(5), "Morning");
        assert_eq!(time_period(6), "Day");
        assert_eq!(time_period(17), "Day");
        assert_eq!(time_period(18), "Evening");
        assert_eq!(time_period(20), "Evening");
        assert_eq!(time_period(21), "Night");
    }

    #[test]
    fn item_display_name_falls_back_to_asset_name() {
        assert_eq!(Item::new("Bug_Worm", None).display_name(), "Bug_Worm");
        assert_eq!(
            Item::new("Bug_Worm", Some("Worm".to_string())).display_name(),
            "Worm"
        );
        assert_eq!(
            Item::new("Bug_Worm", Some(String::new())).display_name(),
            "Bug_Worm"
        );
    }

    #[test]
    fn item_identity_uses_asset_name_only() {
        let with_display = Item::new("Bug_Worm", Some("Worm".to_string()));
        let without_display = Item::new("Bug_Worm", None);
        assert_eq!(with_display, without_display);

        let inventory = Inventory::from(HashMap::from([(with_display, (1, 0))]));
        assert_eq!(inventory.unstarred_count_of_asset("Bug_Worm"), 1);
    }

    #[test]
    fn same_contents_includes_display_metadata() {
        let with_display = Inventory::from(HashMap::from([(
            Item::new("Bug_Worm", Some("Worm".to_string())),
            (1, 0),
        )]));
        let without_display =
            Inventory::from(HashMap::from([(Item::new("Bug_Worm", None), (1, 0))]));

        assert_eq!(with_display, without_display);
        assert!(!with_display.same_contents(&without_display));
        assert!(with_display.same_contents(&with_display.clone()));
    }

    #[test]
    fn subtract_tracks_by_asset_name_with_display_names() {
        let before = Inventory::from(HashMap::from([
            (Item::new("Bug_Worm", Some("Worm".to_string())), (2, 0)),
            (Item::new("Carrot", Some("Carrot".to_string())), (5, 0)),
        ]));
        let after = Inventory::from(HashMap::from([
            (Item::new("Bug_Worm", Some("Worm".to_string())), (1, 0)),
            (Item::new("Carrot", Some("Carrot".to_string())), (5, 0)),
            (
                Item::new("Fish_AlbinoEel", Some("Albino Eel".to_string())),
                (1, 0),
            ),
        ]));

        let diff = after.difference(&before);
        assert_eq!(diff.unstarred_count_of_asset("Bug_Worm"), -1);
        assert_eq!(diff.unstarred_count_of_asset("Carrot"), 0);
        assert_eq!(diff.unstarred_count_of_asset("Fish_AlbinoEel"), 1);
    }

    #[test]
    fn item_category_labels_are_human_readable() {
        assert_eq!(ItemCategory::Fish.label(), "Fish");
        assert_eq!(ItemCategory::FloorTiling.label(), "Floor Tiling");
        assert_eq!(ItemCategory::SpellKit.to_string(), "Spell Kit");
    }

    #[test]
    fn item_storage_category_labels_are_human_readable() {
        assert_eq!(ItemStorageCategory::Fish.label(), "Fish");
        assert_eq!(ItemStorageCategory::Knicknacks.to_string(), "Knicknacks");
    }

    #[test]
    fn inventory_round_trips_storage_categories() {
        let inventory = Inventory::from(HashMap::from([(
            Item::with_category(
                "Carrot",
                Some("Carrot".to_string()),
                Some(ItemCategory::Vegetable),
            )
            .with_storage_categories(vec![
                ItemStorageCategory::Crops,
                ItemStorageCategory::Growables,
            ]),
            (2, 1),
        )]));

        let json = serde_json::to_string(&inventory).unwrap();
        assert!(
            json.contains("\"storage_categories\":[\"Crops\",\"Growables\"]"),
            "{json}"
        );
        let decoded: Inventory = serde_json::from_str(&json).unwrap();
        let item = decoded.entries().next().unwrap().0;
        assert_eq!(
            item.storage_categories,
            vec![ItemStorageCategory::Crops, ItemStorageCategory::Growables]
        );
    }

    #[test]
    fn legacy_inventory_without_storage_categories_still_loads() {
        let json =
            r#"{"Bug_Worm":{"display_name":"Worm","category":"Bug","unstarred":1,"starred":0}}"#;
        let inventory: Inventory = serde_json::from_str(json).unwrap();
        let item = inventory.entries().next().unwrap().0;
        assert_eq!(item.category, Some(ItemCategory::Bug));
        assert!(item.storage_categories.is_empty());
    }

    #[test]
    fn same_contents_includes_storage_categories() {
        let with_storage = Inventory::from(HashMap::from([(
            Item::with_category("Carrot", Some("Carrot".to_string()), None)
                .with_storage_categories(vec![ItemStorageCategory::Crops]),
            (1, 0),
        )]));
        let without_storage = Inventory::from(HashMap::from([(
            Item::with_category("Carrot", Some("Carrot".to_string()), None),
            (1, 0),
        )]));

        assert_eq!(with_storage, without_storage);
        assert!(!with_storage.same_contents(&without_storage));
    }

    #[test]
    fn inventory_round_trips_category() {
        let inventory = Inventory::from(HashMap::from([(
            Item::with_category(
                "Carrot",
                Some("Carrot".to_string()),
                Some(ItemCategory::Vegetable),
            ),
            (2, 1),
        )]));

        let json = serde_json::to_string(&inventory).unwrap();
        assert!(json.contains("\"category\":\"Vegetable\""), "{json}");
        let decoded: Inventory = serde_json::from_str(&json).unwrap();
        let item = decoded.entries().next().unwrap().0;
        assert_eq!(item.category, Some(ItemCategory::Vegetable));
    }

    #[test]
    fn legacy_inventory_without_category_still_loads() {
        let json = r#"{"Bug_Worm":{"display_name":"Worm","unstarred":1,"starred":0}}"#;
        let inventory: Inventory = serde_json::from_str(json).unwrap();
        let item = inventory.entries().next().unwrap().0;
        assert_eq!(item.display_name(), "Worm");
        assert_eq!(item.category, None);
    }

    #[test]
    fn same_contents_includes_category() {
        let with_category = Inventory::from(HashMap::from([(
            Item::with_category(
                "Carrot",
                Some("Carrot".to_string()),
                Some(ItemCategory::Vegetable),
            ),
            (1, 0),
        )]));
        let without_category = Inventory::from(HashMap::from([(
            Item::new("Carrot", Some("Carrot".to_string())),
            (1, 0),
        )]));

        assert_eq!(with_category, without_category);
        assert!(!with_category.same_contents(&without_category));
    }
}
