use enum_iterator::Sequence;
use palia::event::{
    Catch, Character, Fishing as FishingEvent, PaliaEvent, Storage as StorageEvent,
};
use palia::{ITEM_GLOW_WORM, ITEM_WORM, Inventory, InventoryKind, Item};
use std::collections::HashMap;
use std::path::Path;

use crate::app::MainMenuOption::{Fishing, Storage};
use crate::cache::StorageCacheWriter;
use crate::fish::FishCatalog;

#[derive(Debug, Clone)]
pub enum SubMenu {
    Fishing(FishingState),
    Storage(StorageState),
}

#[derive(Debug, PartialEq, Clone, Copy, Sequence)]
pub enum MainMenuOption {
    Fishing,
    Storage,
}
impl MainMenuOption {
    pub fn at_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Fishing),
            1 => Some(Storage),
            _ => None,
        }
    }
    pub fn label(&self) -> String {
        match self {
            Fishing => "Fishing".into(),
            Storage => "Storage".into(),
        }
    }
}

/// Remaining bait in the player's bags, shown above the fishing log.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct BaitCounts {
    pub worms: i32,
    pub glow_worms: i32,
}

impl BaitCounts {
    /// Returns None until the reader has sent a player-inventory snapshot.
    pub fn from_inventories(inventories: &HashMap<InventoryKind, Inventory>) -> Option<Self> {
        let bags = inventories.get(&InventoryKind::PlayerInventory)?;
        Some(Self {
            worms: bags.total_count_of_asset(ITEM_WORM),
            glow_worms: bags.total_count_of_asset(ITEM_GLOW_WORM),
        })
    }
}

#[derive(Debug, Default, Clone)]
pub struct FishingState {
    pub events: Vec<Catch>,
    pub bait_counts: Option<BaitCounts>,
    /// Raw `DA_Fishing_Water_*` asset ID, or None when not fishing.
    pub water_body_name: Option<String>,
    /// Index of the first visible log row. There is no selection, so this is
    /// simply where the user has scrolled to.
    pub offset: usize,
}

impl FishingState {
    /// Total log rows: one per catch, plus one per extra-loot line.
    pub fn total_rows(&self) -> usize {
        self.events
            .iter()
            .map(|catch| 1 + catch.extra_loot.len())
            .sum()
    }

    pub fn push_event(&mut self, catch: Catch) {
        let height = 1 + catch.extra_loot.len();
        let at_top = self.offset == 0;
        self.events.insert(0, catch);
        if !at_top {
            // Keep the catches already on screen in place by pushing the
            // viewport down past the newly inserted rows.
            self.offset += height;
        }
    }

    pub fn cursor_up(&mut self) {
        self.offset = self.offset.saturating_sub(1);
    }

    pub fn cursor_down(&mut self) {
        self.offset = self.offset.saturating_add(1);
    }

    /// Clamps the row offset so the log never scrolls past its end. There is
    /// no selection to keep visible, so this only bounds the scroll.
    pub fn normalize_offset(&mut self, visible_rows: usize) -> usize {
        if visible_rows == 0 {
            self.offset = 0;
            return 0;
        }
        let max_offset = self.total_rows().saturating_sub(visible_rows);
        self.offset = self.offset.min(max_offset);
        self.offset
    }
}

#[derive(Debug, Clone)]
pub struct StorageState {
    pub search_string: String,
    pub inventories: HashMap<InventoryKind, Inventory>,
    pub selected_index: usize,
    pub selected_tab: StorageTab,
    pub offset: usize,
    pub export_status: Option<String>,
}

impl Default for StorageState {
    fn default() -> Self {
        Self {
            search_string: Default::default(),
            inventories: HashMap::new(),
            selected_index: 0,
            selected_tab: StorageTab::Primary,
            offset: 0,
            export_status: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageTab {
    All,
    Primary,
    Lockbox,
    Bags,
}

impl StorageTab {
    pub fn entries() -> Vec<Self> {
        vec![Self::All, Self::Primary, Self::Lockbox, Self::Bags]
    }

    pub fn name(&self) -> &str {
        match self {
            StorageTab::All => "All",
            StorageTab::Primary => "Primary",
            StorageTab::Lockbox => "Lockbox",
            StorageTab::Bags => "Bags",
        }
    }

    fn prev(&self) -> Option<StorageTab> {
        match self {
            StorageTab::All => None,
            StorageTab::Primary => Some(StorageTab::All),
            StorageTab::Lockbox => Some(StorageTab::Primary),
            StorageTab::Bags => Some(StorageTab::Lockbox),
        }
    }

    fn next(&self) -> Option<StorageTab> {
        match self {
            StorageTab::All => Some(StorageTab::Primary),
            StorageTab::Primary => Some(StorageTab::Lockbox),
            StorageTab::Lockbox => Some(StorageTab::Bags),
            StorageTab::Bags => None,
        }
    }
}

impl StorageState {
    pub fn selected_inventory(&self) -> Option<Inventory> {
        match self.selected_tab {
            StorageTab::All => {
                let mut out = Inventory::from(HashMap::new());
                for (_, inv) in &self.inventories {
                    out = out.union(inv)
                }
                Some(out)
            }
            StorageTab::Primary => self
                .inventories
                .get(&InventoryKind::PrimaryStorage)
                .cloned(),
            StorageTab::Lockbox => self
                .inventories
                .get(&InventoryKind::LockboxStorage)
                .cloned(),
            StorageTab::Bags => self
                .inventories
                .get(&InventoryKind::PlayerInventory)
                .cloned(),
        }
    }
    pub fn filtered_items(&self) -> Option<Vec<(Item, (i32, i32))>> {
        let search_string = Some(self.search_string.clone()).filter(|s| !s.is_empty());
        let Some(inventory) = self.selected_inventory() else {
            return None;
        };
        let mut filtered: Vec<(Item, (i32, i32))> = inventory
            .filter(search_string)
            .map(|(i, cs)| (i.clone(), *cs))
            .collect();
        filtered.sort_by(|(i1, (u1, s1)), (i2, (u2, s2))| {
            (u1 + s1)
                .cmp(&(u2 + s2))
                .reverse()
                .then_with(|| i1.display_name().cmp(i2.display_name()))
                .then_with(|| i1.asset_name.cmp(&i2.asset_name))
        });
        Some(filtered)
    }

    /// Returns a tuple of total unstarred and stared items counts in the selected inventory, respecting the filter string
    pub fn total_counts(&self) -> (i32, i32) {
        self.filtered_items().map_or((0, 0), |inventory| {
            inventory
                .into_iter()
                .fold((0, 0), |(unstarred, starred), (_, (u, s))| {
                    (unstarred + u, starred + s)
                })
        })
    }

    /// Returns the number of different items in the selected inventory, respecting the filter string
    pub fn filtered_count(&self) -> usize {
        self.filtered_items().map_or(0, |i| i.len())
    }

    /// Clamps the viewport offset and scrolls just enough to keep the selection visible.
    pub fn normalize_offset(&mut self, len: usize, visible_rows: usize) -> usize {
        if len == 0 || visible_rows == 0 {
            self.offset = 0;
            return 0;
        }
        let selected = self.selected_index.min(len - 1);
        if selected < self.offset {
            self.offset = selected;
        } else if selected >= self.offset + visible_rows {
            self.offset = selected + 1 - visible_rows;
        }
        self.offset = self.offset.min(len.saturating_sub(visible_rows));
        self.offset
    }

    pub fn cursor_up(&mut self) {
        self.selected_index = self.selected_index.saturating_sub(1);
    }

    pub fn cursor_down(&mut self) {
        let len = self.filtered_count();
        self.selected_index = self
            .selected_index
            .saturating_add(1)
            .min(len.saturating_sub(1));
    }

    pub fn prev_tab(&mut self) {
        if let Some(tab) = self.selected_tab.prev() {
            self.selected_tab = tab
        }
    }

    pub fn next_tab(&mut self) {
        if let Some(tab) = self.selected_tab.next() {
            self.selected_tab = tab
        }
    }

    /// Keeps the selection pointing at a real item in the currently filtered list.
    pub fn clamp_selection(&mut self) {
        let len = self.filtered_count();
        self.selected_index = match len {
            0 => 0,
            _ => self.selected_index.min(len - 1),
        };
    }
}

#[derive(Debug, Default)]
pub struct App {
    pub sub_menu: Option<SubMenu>,
    pub selected_menu_index: usize,
    pub inventories: HashMap<InventoryKind, Inventory>,
    pub storage_is_cached: bool,
    pub fishing_log: Vec<Catch>,
    pub fishing_water_body: Option<String>,
    pub fish_catalog: FishCatalog,
    pub character_name: Option<String>,
    cache: Option<StorageCacheWriter>,
}

impl App {
    pub fn new() -> Self {
        App::default()
    }

    /// Replaces the built-in fish table with the JSON file at `path` when it
    /// exists, so it can be edited without rebuilding the UI.
    pub fn enable_fish_data(&mut self, path: impl AsRef<Path>) {
        let path = path.as_ref();
        if !path.exists() {
            return;
        }
        match FishCatalog::load(path) {
            Ok(catalog) => self.fish_catalog = catalog,
            Err(err) => eprintln!("Fish data: {err} (using built-in data)"),
        }
    }

    /// Loads the last storage snapshot from `path` and keeps the cache updated
    /// as live reader events arrive.
    pub fn enable_cache(&mut self, path: impl AsRef<Path>) {
        let writer = StorageCacheWriter::new(path);
        if self.inventories.is_empty()
            && let Some(cached) = writer.cached()
        {
            self.inventories = cached.inventories.clone();
            if self.character_name.is_none() {
                self.character_name = cached.character_name.clone();
            }
            self.storage_is_cached = true;
        }
        self.cache = Some(writer);
    }

    fn persist_cache(&mut self) {
        let Some(cache) = self.cache.as_mut() else {
            return;
        };
        if self.inventories.is_empty() {
            return;
        }
        let _ = cache.save(self.character_name.as_deref(), &self.inventories);
    }

    pub fn handle_event(&mut self, ev: PaliaEvent) {
        match ev {
            PaliaEvent::Storage(StorageEvent::Update(kind, inv)) => {
                self.storage_is_cached = false;
                self.inventories.insert(kind, inv.clone());
                let bait_counts = BaitCounts::from_inventories(&self.inventories);
                if let Some(SubMenu::Fishing(state)) = &mut self.sub_menu {
                    state.bait_counts = bait_counts;
                }
                if let Some(SubMenu::Storage(state)) = &mut self.sub_menu {
                    state.inventories.insert(kind, inv);
                    state.clamp_selection();
                }
                self.persist_cache();
            }
            PaliaEvent::Fishing(FishingEvent::Catch(catch)) => {
                self.fishing_log.insert(0, catch.clone());
                if let Some(SubMenu::Fishing(state)) = &mut self.sub_menu {
                    state.push_event(catch);
                }
            }
            PaliaEvent::Fishing(FishingEvent::Status(status)) => {
                self.fishing_water_body = status.water_body_name.clone();
                if let Some(SubMenu::Fishing(state)) = &mut self.sub_menu {
                    state.water_body_name = status.water_body_name;
                }
            }
            PaliaEvent::Character(Character { name }) => {
                self.character_name = name.filter(|name| !name.is_empty());
                self.persist_cache();
            }
        }
    }
    pub fn navigate_to_selection(&mut self) {
        self.sub_menu = Some(self.selected_screen());
    }
    pub fn navigate_up(&mut self) {
        self.sub_menu = None
    }
    pub fn cursor_up(&mut self) {
        if self.selected_menu_index == 0 {
            return;
        }
        self.set_selected_index(self.selected_menu_index - 1);
    }
    pub fn cursor_down(&mut self) {
        self.set_selected_index(self.selected_menu_index + 1);
    }
    fn set_selected_index(&mut self, index: usize) {
        if let Some(_) = MainMenuOption::at_index(index) {
            self.selected_menu_index = index
        }
    }

    fn selected_option(&self) -> MainMenuOption {
        MainMenuOption::at_index(self.selected_menu_index)
            .expect("invalid main menu selection index")
    }
    pub fn selected_screen(&self) -> SubMenu {
        match self.selected_option() {
            Fishing => SubMenu::Fishing(FishingState {
                events: self.fishing_log.clone(),
                bait_counts: BaitCounts::from_inventories(&self.inventories),
                water_body_name: self.fishing_water_body.clone(),
                ..FishingState::default()
            }),
            Storage => SubMenu::Storage(StorageState {
                inventories: self.inventories.clone(),
                ..StorageState::default()
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    use palia::InventoryKind;

    use super::*;

    fn temp_cache_path(name: &str) -> std::path::PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("palia-{name}-{}-{unique}.json", std::process::id()))
    }

    #[test]
    fn equal_totals_sort_by_name() {
        let inventory = Inventory::from(HashMap::from([
            (Item::new("Zucchini", None), (2, 0)),
            (Item::new("Apple", None), (1, 1)),
            (Item::new("Carrot", None), (2, 0)),
        ]));
        let inventories = HashMap::from([(InventoryKind::PrimaryStorage, inventory)]);
        let state = StorageState {
            inventories,
            ..StorageState::default()
        };

        let names: Vec<String> = state
            .filtered_items()
            .unwrap()
            .into_iter()
            .map(|(item, _)| item.display_name().to_string())
            .collect();

        assert_eq!(
            names.as_ref(),
            [
                String::from("Apple"),
                String::from("Carrot"),
                String::from("Zucchini")
            ]
        );
    }

    #[test]
    fn selection_moves_within_bounds() {
        let inventory = Inventory::from(HashMap::from([
            (Item::new("Apple", None), (2, 0)),
            (Item::new("Carrot", None), (1, 0)),
        ]));
        let inventories = HashMap::from([(InventoryKind::PrimaryStorage, inventory)]);
        let mut state = StorageState {
            inventories,
            ..StorageState::default()
        };

        state.cursor_up();
        assert_eq!(state.selected_index, 0);
        state.cursor_down();
        assert_eq!(state.selected_index, 1);
        state.cursor_down();
        assert_eq!(state.selected_index, 1);
        state.cursor_up();
        assert_eq!(state.selected_index, 0);
    }

    #[test]
    fn selection_clamps_when_filtered_list_shrinks() {
        let inventory = Inventory::from(HashMap::from([
            (Item::new("Apple", None), (2, 0)),
            (Item::new("Carrot", None), (1, 0)),
        ]));
        let inventories = HashMap::from([(InventoryKind::PrimaryStorage, inventory)]);
        let mut state = StorageState {
            inventories,
            ..StorageState::default()
        };
        state.cursor_down();
        assert_eq!(state.selected_index, 1);

        state.search_string = "App".to_string();
        state.clamp_selection();
        assert_eq!(state.selected_index, 0);

        state.search_string = "zzz".to_string();
        state.clamp_selection();
        assert_eq!(state.selected_index, 0);
    }

    #[test]
    fn storage_list_scrolls_to_selection() {
        use ratatui::{Terminal, backend::TestBackend};

        fn screen_text(terminal: &Terminal<TestBackend>) -> String {
            let buffer = terminal.backend().buffer();
            (0..buffer.area.height)
                .map(|y| {
                    (0..buffer.area.width)
                        .map(|x| buffer[(x, y)].symbol())
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join("\n")
        }

        let items = (0..60)
            .map(|i| (Item::new(format!("Item{i:02}"), None), (60 - i, 0)))
            .collect::<HashMap<_, _>>();
        let inventory = Inventory::from(items);
        let inventories = HashMap::from([(InventoryKind::PrimaryStorage, inventory)]);
        let mut app = App {
            sub_menu: Some(SubMenu::Storage(StorageState {
                inventories,
                selected_index: 59,
                ..StorageState::default()
            })),
            ..App::default()
        };

        let mut terminal = Terminal::new(TestBackend::new(80, 20)).unwrap();
        terminal.draw(|f| crate::ui::ui(f, &mut app)).unwrap();

        let screen = screen_text(&terminal);
        assert!(
            screen.contains("Item59"),
            "selected item not visible:\n{screen}"
        );
        assert!(
            !screen.contains("Item00"),
            "list did not scroll down:\n{screen}"
        );
        assert!(
            screen.contains('▲') && screen.contains('█') && screen.contains('▼'),
            "scrollbar not rendered:\n{screen}"
        );
        let lines: Vec<&str> = screen.lines().collect();
        let end_row = lines
            .iter()
            .position(|line| line.contains('▼'))
            .expect("scrollbar end missing");
        assert!(
            lines[end_row - 1].contains('█'),
            "scrollbar thumb did not reach the bottom:\n{screen}"
        );
        assert!(
            screen.contains("47-60 of 60"),
            "scroll progress missing:\n{screen}"
        );
        assert!(
            screen.contains("Total: 1830 (Unstarred: 1830 | Starred: 0)"),
            "total counts missing:\n{screen}"
        );

        if let Some(SubMenu::Storage(state)) = &mut app.sub_menu {
            state.selected_index = 0;
        }
        terminal.draw(|f| crate::ui::ui(f, &mut app)).unwrap();

        let screen = screen_text(&terminal);
        assert!(
            screen.contains("Item00"),
            "list did not scroll up:\n{screen}"
        );
        assert!(
            screen.contains("1-14 of 60"),
            "scroll progress did not update:\n{screen}"
        );
    }

    #[test]
    fn storage_uses_display_name_for_search() {
        let inventory = Inventory::from(HashMap::from([(
            Item::new("Bug_Glow_Worm", Some("Glow Worm".to_string())),
            (3, 1),
        )]));
        let inventories = HashMap::from([(InventoryKind::PrimaryStorage, inventory)]);
        let mut state = StorageState {
            inventories,
            ..StorageState::default()
        };

        let items = state.filtered_items().unwrap();
        assert_eq!(items[0].0.display_name(), "Glow Worm");

        state.search_string = "glow".to_string();
        assert_eq!(state.filtered_count(), 1);

        state.search_string = "Bug_".to_string();
        assert_eq!(state.filtered_count(), 0);
    }

    #[test]
    fn total_counts_respect_filter() {
        let inventory = Inventory::from(HashMap::from([
            (Item::new("Apple", None), (2, 1)),
            (Item::new("Apricot", None), (3, 4)),
            (Item::new("Carrot", None), (5, 6)),
        ]));
        let inventories = HashMap::from([(InventoryKind::PrimaryStorage, inventory)]);
        let mut state = StorageState {
            inventories,
            ..StorageState::default()
        };

        assert_eq!(state.total_counts(), (10, 11));

        state.search_string = "ap".to_string();
        assert_eq!(state.total_counts(), (5, 5));
    }

    #[test]
    fn offset_scrolls_only_at_viewport_edges() {
        let mut state = StorageState {
            selected_index: 0,
            ..StorageState::default()
        };

        assert_eq!(state.normalize_offset(100, 10), 0);

        state.selected_index = 5;
        assert_eq!(state.normalize_offset(100, 10), 0);

        state.selected_index = 10;
        assert_eq!(state.normalize_offset(100, 10), 1);

        state.selected_index = 9;
        assert_eq!(state.normalize_offset(100, 10), 1);

        state.selected_index = 0;
        assert_eq!(state.normalize_offset(100, 10), 0);
    }

    fn test_catch(name: &str) -> Catch {
        Catch {
            real_time_ms: 0,
            game_time: (0, 0),
            time_period: None,
            character_name: None,
            fish_name: Some(name.to_string()),
            is_starred: false,
            water_body_name: None,
            bait: None,
            is_success: true,
            extra_loot: vec![],
        }
    }

    #[test]
    fn fishing_log_stays_at_top_while_new_catches_arrive() {
        let mut state = FishingState::default();
        state.push_event(test_catch("First"));
        state.push_event(test_catch("Second"));

        assert_eq!(state.events[0].fish_name.as_deref(), Some("Second"));
        assert_eq!(state.offset, 0);
    }

    #[test]
    fn fishing_log_keeps_scroll_position_when_scrolled_down() {
        let mut state = FishingState::default();
        for name in ["Oldest", "Middle", "Newest"] {
            state.push_event(test_catch(name));
        }
        state.offset = 2;

        let mut newest = test_catch("Incoming");
        newest.extra_loot.push(palia::event::ExtraLoot {
            item_name: "Coin".to_string(),
            is_starred: false,
            quantity: 2,
        });
        state.push_event(newest);

        // The new catch adds two rows above the viewport, so the offset moves
        // down to keep the catches already on screen in place.
        assert_eq!(state.offset, 4);
        assert_eq!(state.events[3].fish_name.as_deref(), Some("Oldest"));
    }

    #[test]
    fn fishing_log_scrolls_immediately_without_selection() {
        let mut state = FishingState::default();
        for name in ["A", "B", "C"] {
            state.push_event(test_catch(name));
        }

        state.cursor_down();
        assert_eq!(state.offset, 1);
        state.cursor_up();
        assert_eq!(state.offset, 0);
        state.cursor_up();
        assert_eq!(state.offset, 0);

        // Scrolling is clamped to the end of the log (3 rows, 2 visible).
        state.offset = 99;
        assert_eq!(state.normalize_offset(2), 1);
    }

    #[test]
    fn bait_counts_come_from_player_bags() {
        let bags = Inventory::from(HashMap::from([
            (Item::new(ITEM_WORM, None), (12, 0)),
            (Item::new(ITEM_GLOW_WORM, None), (3, 1)),
            (Item::new("Carrot", None), (9, 0)),
        ]));
        let inventories = HashMap::from([
            (InventoryKind::PlayerInventory, bags),
            (
                InventoryKind::PrimaryStorage,
                Inventory::from(HashMap::from([(Item::new(ITEM_WORM, None), (99, 0))])),
            ),
        ]);

        assert_eq!(
            BaitCounts::from_inventories(&inventories),
            Some(BaitCounts {
                worms: 12,
                glow_worms: 4,
            })
        );
        assert_eq!(BaitCounts::from_inventories(&HashMap::new()), None);
    }

    #[test]
    fn fishing_bait_counts_follow_player_inventory() {
        let mut app = App::new();
        app.handle_event(PaliaEvent::Storage(StorageEvent::Update(
            InventoryKind::PlayerInventory,
            Inventory::from(HashMap::from([(Item::new(ITEM_WORM, None), (7, 0))])),
        )));
        app.sub_menu = Some(app.selected_screen());

        let Some(SubMenu::Fishing(state)) = &app.sub_menu else {
            panic!("fishing screen missing");
        };
        assert_eq!(
            state.bait_counts,
            Some(BaitCounts {
                worms: 7,
                glow_worms: 0,
            })
        );

        app.handle_event(PaliaEvent::Storage(StorageEvent::Update(
            InventoryKind::PlayerInventory,
            Inventory::from(HashMap::from([
                (Item::new(ITEM_WORM, None), (5, 0)),
                (Item::new(ITEM_GLOW_WORM, None), (2, 0)),
            ])),
        )));

        let Some(SubMenu::Fishing(state)) = &app.sub_menu else {
            panic!("fishing screen missing");
        };
        assert_eq!(
            state.bait_counts,
            Some(BaitCounts {
                worms: 5,
                glow_worms: 2,
            })
        );
    }

    #[test]
    fn fishing_view_shows_colored_bait_counts_above_log() {
        use ratatui::{Terminal, backend::TestBackend};

        fn screen_text(terminal: &Terminal<TestBackend>) -> String {
            let buffer = terminal.backend().buffer();
            (0..buffer.area.height)
                .map(|y| {
                    (0..buffer.area.width)
                        .map(|x| buffer[(x, y)].symbol())
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join("\n")
        }

        fn count_color(
            buffer: &ratatui::buffer::Buffer,
            prefix: &str,
            count: &str,
        ) -> ratatui::style::Color {
            let needle = format!("{prefix}{count}");
            for y in 0..buffer.area.height {
                let row: String = (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect();
                if let Some(byte_index) = row.find(&needle) {
                    let x = row[..byte_index].chars().count() + prefix.chars().count();
                    return buffer[(x as u16, y)].fg;
                }
            }
            panic!("{needle} not found");
        }

        fn text_color(buffer: &ratatui::buffer::Buffer, needle: &str) -> ratatui::style::Color {
            for y in 0..buffer.area.height {
                let row: String = (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect();
                if let Some(byte_index) = row.find(needle) {
                    let x = row[..byte_index].chars().count();
                    return buffer[(x as u16, y)].fg;
                }
            }
            panic!("{needle} not found");
        }

        let mut app = App {
            sub_menu: Some(SubMenu::Fishing(FishingState {
                events: vec![test_catch("Fish")],
                bait_counts: Some(BaitCounts {
                    worms: 12,
                    glow_worms: 4,
                }),
                ..FishingState::default()
            })),
            ..App::default()
        };

        let mut terminal = Terminal::new(TestBackend::new(80, 20)).unwrap();
        terminal.draw(|f| crate::ui::ui(f, &mut app)).unwrap();
        let screen = screen_text(&terminal);
        assert!(
            screen.contains(" Status | Not Fishing | Worms: 12 | Glow Worms: 4 "),
            "{screen}"
        );
        let worms = screen.find("Worms: 12").expect("worm count missing");
        let glow = screen
            .find("Glow Worms: 4")
            .expect("glow worm count missing");
        let log = screen.find("Fishing Log").expect("log missing");
        assert!(worms < log && glow < log, "{screen}");

        let buffer = terminal.backend().buffer();
        assert_eq!(
            count_color(buffer, "Worms: ", "12"),
            ratatui::style::Color::LightMagenta
        );
        assert_eq!(
            text_color(buffer, "Worms: 12"),
            ratatui::style::Color::LightMagenta
        );
        assert_eq!(
            count_color(buffer, "Glow Worms: ", "4"),
            ratatui::style::Color::LightGreen
        );
        assert_eq!(
            text_color(buffer, "Glow Worms: 4"),
            ratatui::style::Color::LightGreen
        );

        if let Some(SubMenu::Fishing(state)) = &mut app.sub_menu {
            state.bait_counts = None;
        }
        terminal.draw(|f| crate::ui::ui(f, &mut app)).unwrap();
        let screen = screen_text(&terminal);
        assert!(screen.contains("Waiting for bag data..."), "{screen}");
    }

    #[test]
    fn fishing_status_lists_zone_fish_grouped_by_bait() {
        use crate::fish::FishCatalog;
        use ratatui::{
            Terminal,
            backend::TestBackend,
            style::{Color, Modifier},
        };

        let catalog = FishCatalog::from_json(
            r#"{
                "fish": [
                    {"name": "Pond Legend", "rarity": "Legendary", "baits": ["None"], "zones": ["Ponds"]},
                    {"name": "Pond Floater", "rarity": "Common", "baits": ["None"], "zones": ["Ponds"]},
                    {"name": "Pond Wormer", "rarity": "Rare", "baits": ["Worm"], "zones": ["Ponds"]},
                    {"name": "Pond Glower", "rarity": "Epic", "baits": ["GlowWorm"], "zones": ["Ponds"], "time_periods": ["Night"]},
                    {"name": "Pond Dawn", "rarity": "Common", "baits": ["GlowWorm"], "zones": ["Ponds"], "time_periods": ["Morning"]},
                    {"name": "River Fish", "rarity": "Uncommon", "baits": ["Worm"], "zones": ["Kilima Rivers"]}
                ]
            }"#,
        )
        .unwrap();
        let mut app = App {
            fish_catalog: catalog,
            sub_menu: Some(SubMenu::Fishing(FishingState {
                water_body_name: Some("DA_Fishing_Water_Village_Pond".to_string()),
                ..FishingState::default()
            })),
            ..App::default()
        };

        let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
        // 15:00 game time: Night starts in 15 real minutes.
        terminal
            .draw(|f| crate::ui::ui_at(f, &mut app, 2250))
            .unwrap();
        let buffer = terminal.backend().buffer();
        let screen: String = (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");

        for needle in [
            " No Bait ",
            " Worms ",
            " Glow Worms ",
            "Available now",
            "Night (in 15 mins)",
            "Morning (in 30 mins)",
            "Pond Legend",
            "Pond Floater",
            "Pond Wormer",
            "Pond Glower",
            "Pond Dawn",
        ] {
            assert!(screen.contains(needle), "missing {needle}\n{screen}");
        }
        assert!(!screen.contains("River Fish"), "{screen}");
        let night = screen.find("Night (in 15 mins)").unwrap();
        let glower = screen.find("Pond Glower").unwrap();
        let morning = screen.find("Morning (in 30 mins)").unwrap();
        let dawn = screen.find("Pond Dawn").unwrap();
        assert!(
            night < glower && glower < morning && morning < dawn,
            "{screen}"
        );

        let find = |needle: &str| -> (u16, u16) {
            for y in 0..buffer.area.height {
                let row: String = (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect();
                if let Some(byte_index) = row.find(needle) {
                    let x = row[..byte_index].chars().count() as u16;
                    return (x, y);
                }
            }
            panic!("{needle} not found");
        };

        // Availability headings are white for now and dark gray for later.
        let (x, y) = find("Available now");
        assert_eq!(buffer[(x, y)].fg, Color::White);
        let (x, y) = find("Night (in 15 mins)");
        assert_eq!(buffer[(x, y)].fg, Color::DarkGray);
        let (x, y) = find("Morning (in 30 mins)");
        assert_eq!(buffer[(x, y)].fg, Color::DarkGray);

        // Fish names keep their rarity colour whether or not they are available.
        let (x, y) = find(" Pond Legend");
        assert_eq!(buffer[(x + 1, y)].fg, Color::Rgb(255, 165, 0));
        let (x, y) = find(" Pond Floater");
        assert_eq!(buffer[(x + 1, y)].fg, Color::White);
        let (x, y) = find(" Pond Wormer");
        assert_eq!(buffer[(x + 1, y)].fg, Color::LightBlue);
        let (x, y) = find(" Pond Glower");
        assert_eq!(buffer[(x + 1, y)].fg, Color::LightMagenta);
        assert!(!buffer[(x + 1, y)].modifier.contains(Modifier::DIM));
        let (x, y) = find(" Pond Dawn");
        assert_eq!(buffer[(x + 1, y)].fg, Color::White);

        // Bait block titles and borders use the bait accent colours.
        for (title, color) in [
            (" Worms ", Color::LightMagenta),
            (" Glow Worms ", Color::LightGreen),
        ] {
            let (x, y) = find(title);
            assert_eq!(buffer[(x, y)].fg, color, "{title} title color");
            let mut corner = x;
            while buffer[(corner, y)].symbol() != "┌" {
                corner -= 1;
            }
            assert_eq!(buffer[(corner, y)].fg, color, "{title} border color");
        }

        // Once not fishing, the fish lists disappear again.
        if let Some(SubMenu::Fishing(state)) = &mut app.sub_menu {
            state.water_body_name = None;
        }
        terminal
            .draw(|f| crate::ui::ui_at(f, &mut app, 2250))
            .unwrap();
        let buffer = terminal.backend().buffer();
        let screen: String = (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(screen.contains(" Status | Not Fishing "), "{screen}");
        assert!(!screen.contains("Pond Floater"), "{screen}");
        assert!(!screen.contains(" No Bait "), "{screen}");
    }

    #[test]
    fn fishing_status_flows_fish_names_horizontally() {
        use crate::fish::FishCatalog;
        use ratatui::{Terminal, backend::TestBackend};

        let catalog = FishCatalog::from_json(
            r#"{
                "fish": [
                    {"name": "Fish 1", "rarity": "Common", "baits": ["None"], "zones": ["Ponds"]},
                    {"name": "Fish 2", "rarity": "Uncommon", "baits": ["None"], "zones": ["Ponds"]},
                    {"name": "Fish 3", "rarity": "Rare", "baits": ["None"], "zones": ["Ponds"]},
                    {"name": "Fish 4", "rarity": "Epic", "baits": ["None"], "zones": ["Ponds"]},
                    {"name": "Fish 5", "rarity": "Legendary", "baits": ["None"], "zones": ["Ponds"]},
                    {"name": "Fish 6", "rarity": "Common", "baits": ["None"], "zones": ["Ponds"]}
                ]
            }"#,
        )
        .unwrap();
        let mut app = App {
            fish_catalog: catalog,
            sub_menu: Some(SubMenu::Fishing(FishingState {
                water_body_name: Some("DA_Fishing_Water_Village_Pond".to_string()),
                ..FishingState::default()
            })),
            ..App::default()
        };

        let mut terminal = Terminal::new(TestBackend::new(160, 20)).unwrap();
        terminal.draw(|f| crate::ui::ui_at(f, &mut app, 0)).unwrap();
        let buffer = terminal.backend().buffer();
        let screen: String = (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");

        // All fish are available (no time periods), so they share one heading
        // and flow left-to-right in rarity order, separated by two spaces.
        assert!(screen.contains("Available now"), "{screen}");
        assert!(
            screen.contains("Fish 5  Fish 4  Fish 3  Fish 2  Fish 1  Fish 6"),
            "{screen}"
        );
    }

    #[test]
    fn fishing_status_event_shows_location_group_and_clears() {
        use palia::event::FishingStatus;
        use ratatui::{Terminal, backend::TestBackend};

        fn screen_text(terminal: &Terminal<TestBackend>) -> String {
            let buffer = terminal.backend().buffer();
            (0..buffer.area.height)
                .map(|y| {
                    (0..buffer.area.width)
                        .map(|x| buffer[(x, y)].symbol())
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join("\n")
        }

        let mut app = App::new();
        app.sub_menu = Some(SubMenu::Fishing(FishingState::default()));

        app.handle_event(PaliaEvent::Fishing(FishingEvent::Status(FishingStatus {
            water_body_name: Some("DA_Fishing_Water_AZ1_River".to_string()),
        })));
        let SubMenu::Fishing(state) = app.selected_screen() else {
            panic!("fishing screen missing");
        };
        assert_eq!(
            state.water_body_name.as_deref(),
            Some("DA_Fishing_Water_AZ1_River")
        );

        let mut terminal = Terminal::new(TestBackend::new(100, 20)).unwrap();
        terminal.draw(|f| crate::ui::ui(f, &mut app)).unwrap();
        let screen = screen_text(&terminal);
        assert!(
            screen.contains(" Status | Fishing in Bahari Rivers "),
            "{screen}"
        );
        assert!(!screen.contains("DA_Fishing_Water"), "{screen}");

        // The zone is rendered in blue.
        let buffer = terminal.backend().buffer();
        let mut zone_color = None;
        for y in 0..buffer.area.height {
            let row: String = (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect();
            if let Some(byte_index) = row.find("Fishing in Bahari Rivers") {
                let x = row[..byte_index].chars().count() + "Fishing in ".chars().count();
                zone_color = Some(buffer[(x as u16, y)].fg);
                break;
            }
        }
        assert_eq!(zone_color, Some(ratatui::style::Color::LightBlue));

        app.handle_event(PaliaEvent::Fishing(FishingEvent::Status(FishingStatus {
            water_body_name: None,
        })));
        terminal.draw(|f| crate::ui::ui(f, &mut app)).unwrap();
        let screen = screen_text(&terminal);
        assert!(screen.contains(" Status | Not Fishing "), "{screen}");
    }

    #[test]
    fn character_event_updates_title_name() {
        let mut app = App::new();
        app.handle_event(PaliaEvent::Character(Character {
            name: Some("Samjo".to_string()),
        }));
        assert_eq!(app.character_name.as_deref(), Some("Samjo"));

        app.handle_event(PaliaEvent::Character(Character { name: None }));
        assert_eq!(app.character_name, None);

        app.handle_event(PaliaEvent::Character(Character {
            name: Some(String::new()),
        }));
        assert_eq!(app.character_name, None);
    }

    #[test]
    fn title_shows_character_name_only_when_resolved() {
        use ratatui::{Terminal, backend::TestBackend};

        fn screen_text(terminal: &Terminal<TestBackend>) -> String {
            let buffer = terminal.backend().buffer();
            (0..buffer.area.height)
                .map(|y| {
                    (0..buffer.area.width)
                        .map(|x| buffer[(x, y)].symbol())
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join("\n")
        }

        let mut app = App {
            character_name: Some("Samjo".to_string()),
            ..App::default()
        };
        let mut terminal = Terminal::new(TestBackend::new(80, 20)).unwrap();
        terminal.draw(|f| crate::ui::ui(f, &mut app)).unwrap();
        let screen = screen_text(&terminal);
        assert!(screen.contains("Palia Tools - Samjo"), "{screen}");

        app.character_name = None;
        terminal.draw(|f| crate::ui::ui(f, &mut app)).unwrap();
        let screen = screen_text(&terminal);
        assert!(screen.contains("Palia Tools"), "{screen}");
        assert!(!screen.contains("Palia Tools -"), "{screen}");
    }

    #[test]
    fn storage_events_persist_and_reload_every_inventory_kind() {
        let path = temp_cache_path("app-cache");
        let primary = Inventory::from(HashMap::from([(
            Item::new("Carrot", Some("Carrot".to_string())),
            (2, 1),
        )]));
        let lockbox = Inventory::from(HashMap::from([(
            Item::new("Bug_Worm", Some("Worm".to_string())),
            (7, 0),
        )]));
        let bags = Inventory::from(HashMap::from([(
            Item::new("Fish_Carp", Some("Carp".to_string())),
            (0, 3),
        )]));

        let mut app = App::new();
        app.enable_cache(&path);
        assert!(!app.storage_is_cached);
        for (kind, inventory) in [
            (InventoryKind::PrimaryStorage, &primary),
            (InventoryKind::LockboxStorage, &lockbox),
            (InventoryKind::PlayerInventory, &bags),
        ] {
            app.handle_event(PaliaEvent::Storage(StorageEvent::Update(
                kind,
                inventory.clone(),
            )));
        }
        app.handle_event(PaliaEvent::Character(Character {
            name: Some("Samjo".to_string()),
        }));
        assert!(!app.storage_is_cached);

        let mut reloaded = App::new();
        reloaded.enable_cache(&path);
        assert!(reloaded.storage_is_cached);
        assert_eq!(
            reloaded.inventories[&InventoryKind::PrimaryStorage],
            primary
        );
        assert_eq!(
            reloaded.inventories[&InventoryKind::LockboxStorage],
            lockbox
        );
        assert_eq!(reloaded.inventories[&InventoryKind::PlayerInventory], bags);
        assert_eq!(reloaded.character_name.as_deref(), Some("Samjo"));
        fs::remove_file(path).ok();
    }

    #[test]
    fn live_storage_events_keep_each_tab_separate() {
        let mut app = App::new();
        app.handle_event(PaliaEvent::Storage(StorageEvent::Update(
            InventoryKind::PrimaryStorage,
            Inventory::from(HashMap::from([(Item::new("Carrot", None), (1, 0))])),
        )));
        app.handle_event(PaliaEvent::Storage(StorageEvent::Update(
            InventoryKind::LockboxStorage,
            Inventory::from(HashMap::from([(Item::new("Worm", None), (2, 0))])),
        )));

        app.selected_menu_index = 1;
        app.sub_menu = Some(app.selected_screen());
        let Some(SubMenu::Storage(state)) = &mut app.sub_menu else {
            panic!("storage screen missing");
        };

        state.selected_tab = StorageTab::Primary;
        assert_eq!(state.filtered_count(), 1);
        assert_eq!(
            state.filtered_items().unwrap()[0].0.asset_name.as_str(),
            "Carrot"
        );

        state.selected_tab = StorageTab::Lockbox;
        assert_eq!(state.filtered_count(), 1);
        assert_eq!(
            state.filtered_items().unwrap()[0].0.asset_name.as_str(),
            "Worm"
        );

        state.selected_tab = StorageTab::Bags;
        assert_eq!(state.filtered_count(), 0);

        state.selected_tab = StorageTab::All;
        assert_eq!(state.filtered_count(), 2);
        assert_eq!(state.total_counts(), (3, 0));
    }

    #[test]
    fn storage_view_labels_cached_snapshot() {
        use ratatui::{Terminal, backend::TestBackend};

        fn screen_text(terminal: &Terminal<TestBackend>) -> String {
            let buffer = terminal.backend().buffer();
            (0..buffer.area.height)
                .map(|y| {
                    (0..buffer.area.width)
                        .map(|x| buffer[(x, y)].symbol())
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join("\n")
        }

        let inventory = Inventory::from(HashMap::from([(
            Item::new("Carrot", Some("Carrot".to_string())),
            (2, 1),
        )]));
        let inventories = HashMap::from([(InventoryKind::PrimaryStorage, inventory)]);
        let mut app = App {
            sub_menu: Some(SubMenu::Storage(StorageState {
                inventories,
                ..StorageState::default()
            })),
            storage_is_cached: true,
            ..App::default()
        };

        let mut terminal = Terminal::new(TestBackend::new(80, 20)).unwrap();
        terminal.draw(|f| crate::ui::ui(f, &mut app)).unwrap();
        let screen = screen_text(&terminal);
        assert!(screen.contains("Cached | Total: 3"), "{screen}");

        app.storage_is_cached = false;
        terminal.draw(|f| crate::ui::ui(f, &mut app)).unwrap();
        let screen = screen_text(&terminal);
        assert!(!screen.contains("Cached"), "{screen}");
        assert!(screen.contains("Total: 3"), "{screen}");
    }

    #[test]
    fn storage_view_shows_export_hint_and_status() {
        use ratatui::{Terminal, backend::TestBackend};

        fn screen_text(terminal: &Terminal<TestBackend>) -> String {
            let buffer = terminal.backend().buffer();
            (0..buffer.area.height)
                .map(|y| {
                    (0..buffer.area.width)
                        .map(|x| buffer[(x, y)].symbol())
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join("\n")
        }

        let inventory = Inventory::from(HashMap::from([(
            Item::new("Carrot", Some("Carrot".to_string())),
            (2, 1),
        )]));
        let inventories = HashMap::from([(InventoryKind::PrimaryStorage, inventory)]);
        let mut app = App {
            sub_menu: Some(SubMenu::Storage(StorageState {
                inventories,
                ..StorageState::default()
            })),
            ..App::default()
        };

        let mut terminal = Terminal::new(TestBackend::new(80, 20)).unwrap();
        terminal.draw(|f| crate::ui::ui(f, &mut app)).unwrap();
        let screen = screen_text(&terminal);
        assert!(screen.contains("<Ctrl-E> export"), "{screen}");

        if let Some(SubMenu::Storage(state)) = &mut app.sub_menu {
            state.export_status = Some(" Exported 2 items to storage.csv ".to_string());
        }
        terminal.draw(|f| crate::ui::ui(f, &mut app)).unwrap();
        let screen = screen_text(&terminal);
        assert!(
            screen.contains("Exported 2 items to storage.csv"),
            "{screen}"
        );
    }

    #[test]
    fn storage_items_show_category_tag() {
        use palia::ItemCategory;
        use ratatui::{Terminal, backend::TestBackend, style::Color};

        let inventory = Inventory::from(HashMap::from([
            (
                Item::with_category(
                    "Carrot",
                    Some("Carrot".to_string()),
                    Some(ItemCategory::Vegetable),
                ),
                (2, 1),
            ),
            (Item::new("Mystery", None), (1, 0)),
        ]));
        let inventories = HashMap::from([(InventoryKind::PrimaryStorage, inventory)]);
        let mut app = App {
            sub_menu: Some(SubMenu::Storage(StorageState {
                inventories,
                ..StorageState::default()
            })),
            ..App::default()
        };

        let mut terminal = Terminal::new(TestBackend::new(80, 20)).unwrap();
        terminal.draw(|f| crate::ui::ui(f, &mut app)).unwrap();
        let buffer = terminal.backend().buffer();
        let screen: String = (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");

        assert!(screen.contains("Carrot: 2/1 [Vegetable]"), "{screen}");
        assert!(screen.contains("Mystery: 1/0"), "{screen}");
        assert!(!screen.contains("Mystery: 1/0 ["), "{screen}");

        // The category tag is muted while the name/counts stay normal.
        let (tag_x, tag_y) = (0..buffer.area.height)
            .find_map(|y| {
                let row: String = (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect();
                row.find("[Vegetable]")
                    .map(|byte| (row[..byte].chars().count() as u16, y))
            })
            .expect("category tag not found");
        assert_eq!(buffer[(tag_x, tag_y)].fg, Color::DarkGray);
    }

    #[test]
    fn fishing_render_groups_extra_loot_under_catch() {
        use ratatui::{Terminal, backend::TestBackend};

        fn screen_text(terminal: &Terminal<TestBackend>) -> String {
            let buffer = terminal.backend().buffer();
            (0..buffer.area.height)
                .map(|y| {
                    (0..buffer.area.width)
                        .map(|x| buffer[(x, y)].symbol())
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join("\n")
        }

        let mut newest = test_catch("FishNew");
        newest.extra_loot.push(palia::event::ExtraLoot {
            item_name: "Coin".to_string(),
            is_starred: false,
            quantity: 2,
        });
        let mut app = App {
            sub_menu: Some(SubMenu::Fishing(FishingState {
                events: vec![newest, test_catch("FishOld")],
                ..FishingState::default()
            })),
            ..App::default()
        };

        let mut terminal = Terminal::new(TestBackend::new(120, 20)).unwrap();
        terminal.draw(|f| crate::ui::ui(f, &mut app)).unwrap();
        let screen = screen_text(&terminal);

        let new_pos = screen.find("FishNew").expect("new catch missing");
        let loot_pos = screen.find("↳ 2× Coin").expect("extra loot missing");
        let old_pos = screen.find("FishOld").expect("old catch missing");
        assert!(new_pos < loot_pos && loot_pos < old_pos, "{screen}");
        assert!(screen.contains("1-2 of 2"), "{screen}");
    }

    #[test]
    fn fishing_log_colors_timestamp_outcome_fish_and_bait() {
        use crate::fish::FishCatalog;
        use ratatui::{
            Terminal,
            backend::TestBackend,
            style::{Color, Modifier},
        };

        fn find(buffer: &ratatui::buffer::Buffer, needle: &str) -> (u16, u16) {
            for y in 0..buffer.area.height {
                let row: String = (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect();
                if let Some(byte_index) = row.find(needle) {
                    let x = row[..byte_index].chars().count() as u16;
                    return (x, y);
                }
            }
            panic!("{needle} not found");
        }

        let catalog = FishCatalog::from_json(
            r#"{
                "fish": [
                    {"name": "Bahari Pike", "rarity": "Rare", "baits": ["Worm"], "zones": ["Bahari Rivers"]}
                ]
            }"#,
        )
        .unwrap();

        let mut hit = test_catch("Bahari Pike");
        hit.time_period = Some("Day".to_string());
        hit.game_time = (14, 3);
        hit.water_body_name = Some("DA_Fishing_Water_AZ1_River".to_string());
        hit.bait = Some("Worm".to_string());
        hit.is_starred = true;
        hit.extra_loot.push(palia::event::ExtraLoot {
            item_name: "Coin".to_string(),
            is_starred: false,
            quantity: 2,
        });
        let mut miss = test_catch("Mottled Gobi");
        miss.is_success = false;
        miss.time_period = Some("Night".to_string());
        miss.game_time = (21, 45);
        miss.water_body_name = Some("DA_Fishing_Water_AZ1_River".to_string());
        miss.bait = Some("GlowWorm".to_string());

        let mut app = App {
            fish_catalog: catalog,
            sub_menu: Some(SubMenu::Fishing(FishingState {
                events: vec![miss, hit],
                ..FishingState::default()
            })),
            ..App::default()
        };

        let mut terminal = Terminal::new(TestBackend::new(120, 20)).unwrap();
        terminal.draw(|f| crate::ui::ui(f, &mut app)).unwrap();
        let buffer = terminal.backend().buffer();
        let screen: String = (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");

        // Concise log format: game time, outcome glyph, fish, zone, bait.
        assert!(
            screen.contains("14:03  ★ Bahari Pike · Bahari Rivers · Worm"),
            "{screen}"
        );
        assert!(
            screen.contains("21:45  ✗ Mottled Gobi · Bahari Rivers · Glow Worm"),
            "{screen}"
        );
        assert!(screen.contains("       ↳ 2× Coin"), "{screen}");
        for absent in ["Success", "Failure", "bait:", "extra loot", "from "] {
            assert!(
                !screen.contains(absent),
                "old label {absent:?} in:\n{screen}"
            );
        }

        // The game clock is dim; the marker column sits two spaces after it.
        let (marker_x, y) = find(buffer, "★ Bahari Pike");
        let name_x = marker_x + "★ ".chars().count() as u16;
        let time_x = marker_x - 7;
        assert_eq!(buffer[(time_x, y)].symbol(), "1");
        assert_eq!(buffer[(time_x, y)].fg, Color::DarkGray);

        // Star is gold, the fish name keeps its rarity colour, zone is muted.
        assert_eq!(buffer[(marker_x, y)].fg, Color::Rgb(255, 215, 0));
        assert_eq!(buffer[(name_x, y)].fg, Color::LightBlue);
        assert_eq!(
            buffer[(name_x + "Bahari Pike".chars().count() as u16 + 1, y)].fg,
            Color::DarkGray
        );
        // There is no selection, so nothing is rendered in inverse video.
        assert!(
            !buffer[(name_x, y)].modifier.contains(Modifier::REVERSED),
            "log line should not be highlighted"
        );

        // A failed reel shows a red cross and a dark red fish name, regardless
        // of rarity; the bait keeps its accent colour.
        let (marker_x, y) = find(buffer, "✗ Mottled Gobi");
        let name_x = marker_x + "✗ ".chars().count() as u16;
        let time_x = marker_x - 7;
        assert_eq!(buffer[(time_x, y)].fg, Color::DarkGray);
        assert_eq!(buffer[(marker_x, y)].fg, Color::Red);
        assert_eq!(buffer[(name_x, y)].fg, Color::Red);
        let bait_x = name_x + "Mottled Gobi · Bahari Rivers · ".chars().count() as u16;
        assert_eq!(buffer[(bait_x, y)].fg, Color::LightGreen);

        let (marker_x, y) = find(buffer, "★ Bahari Pike");
        let name_x = marker_x + "★ ".chars().count() as u16;
        let bait_x = name_x + "Bahari Pike · Bahari Rivers · ".chars().count() as u16;
        assert_eq!(buffer[(bait_x, y)].fg, Color::LightMagenta);
    }
}
