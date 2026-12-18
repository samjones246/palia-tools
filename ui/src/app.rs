use enum_iterator::Sequence;
use palia::event::{
    Catch, Character, Fishing as FishingEvent, PaliaEvent, Storage as StorageEvent,
};
use palia::{Inventory, Item};
use std::path::Path;

use crate::app::MainMenuOption::{Fishing, Storage};
use crate::cache::StorageCacheWriter;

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

#[derive(Debug, Default, Clone)]
pub struct FishingState {
    pub events: Vec<Catch>,
    pub selected_index: usize,
    pub offset: usize,
}

impl FishingState {
    pub fn push_event(&mut self, catch: Catch) {
        let anchored_to_top = self.selected_index == 0;
        let height = 1 + catch.extra_loot.len();
        self.events.insert(0, catch);
        if anchored_to_top {
            self.selected_index = 0;
            self.offset = 0;
        } else {
            self.selected_index += 1;
            self.offset += height;
        }
    }

    pub fn cursor_up(&mut self) {
        self.selected_index = self.selected_index.saturating_sub(1);
    }

    pub fn cursor_down(&mut self) {
        let len = self.events.len();
        self.selected_index = self
            .selected_index
            .saturating_add(1)
            .min(len.saturating_sub(1));
    }

    pub fn clamp_selection(&mut self) {
        let len = self.events.len();
        self.selected_index = match len {
            0 => 0,
            _ => self.selected_index.min(len - 1),
        };
    }

    /// Clamps the row offset and scrolls just enough to keep the selected
    /// catch (including any extra-loot lines) fully visible.
    pub fn normalize_offset(&mut self, visible_rows: usize) -> usize {
        self.clamp_selection();
        if self.events.is_empty() || visible_rows == 0 {
            self.offset = 0;
            return 0;
        }

        let mut total_rows = 0;
        let mut selected_start = 0;
        let mut selected_end = 0;
        for (index, catch) in self.events.iter().enumerate() {
            let height = 1 + catch.extra_loot.len();
            if index == self.selected_index {
                selected_start = total_rows;
                selected_end = total_rows + height;
            }
            total_rows += height;
        }

        if selected_start < self.offset {
            self.offset = selected_start;
        } else if selected_end > self.offset + visible_rows {
            self.offset = selected_end - visible_rows;
        }
        self.offset = self.offset.min(total_rows.saturating_sub(visible_rows));
        self.offset
    }
}

#[derive(Debug, Clone)]
pub struct StorageState {
    pub search_string: String,
    pub inventory: Option<Inventory>,
    pub selected_index: usize,
    pub offset: usize,
    pub export_status: Option<String>,
}

impl Default for StorageState {
    fn default() -> Self {
        Self {
            search_string: Default::default(),
            inventory: None,
            selected_index: 0,
            offset: 0,
            export_status: None,
        }
    }
}

impl StorageState {
    pub fn filtered_items(&self) -> Option<Vec<(&Item, &(i32, i32))>> {
        let search_string = Some(self.search_string.clone()).filter(|s| !s.is_empty());
        let Some(inventory) = self.inventory.as_ref() else {
            return None;
        };
        let mut filtered: Vec<(&Item, &(i32, i32))> = inventory.filter(search_string).collect();
        filtered.sort_by(|(i1, (u1, s1)), (i2, (u2, s2))| {
            (u1 + s1)
                .cmp(&(u2 + s2))
                .reverse()
                .then_with(|| i1.display_name().cmp(i2.display_name()))
                .then_with(|| i1.asset_name.cmp(&i2.asset_name))
        });
        Some(filtered)
    }

    pub fn total_counts(&self) -> (i32, i32) {
        let search_string = Some(self.search_string.clone()).filter(|s| !s.is_empty());
        self.inventory.as_ref().map_or((0, 0), |inventory| {
            inventory
                .filter(search_string)
                .fold((0, 0), |(unstarred, starred), (_, &(u, s))| {
                    (unstarred + u, starred + s)
                })
        })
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

    pub fn filtered_count(&self) -> usize {
        let search_string = Some(self.search_string.clone()).filter(|s| !s.is_empty());
        self.inventory
            .as_ref()
            .map_or(0, |inventory| inventory.filter(search_string).count())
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
    pub storage: Option<Inventory>,
    pub storage_is_cached: bool,
    pub fishing_log: Vec<Catch>,
    pub character_name: Option<String>,
    cache: Option<StorageCacheWriter>,
}

impl App {
    pub fn new() -> Self {
        App::default()
    }

    /// Loads the last storage snapshot from `path` and keeps the cache updated
    /// as live reader events arrive.
    pub fn enable_cache(&mut self, path: impl AsRef<Path>) {
        let writer = StorageCacheWriter::new(path);
        if self.storage.is_none()
            && let Some(cached) = writer.cached()
        {
            self.storage = Some(cached.inventory.clone());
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
        let Some(inventory) = self.storage.as_ref() else {
            return;
        };
        let _ = cache.save(self.character_name.as_deref(), inventory);
    }

    pub fn handle_event(&mut self, ev: PaliaEvent) {
        match ev {
            PaliaEvent::Storage(StorageEvent::Update(inv)) => {
                self.storage_is_cached = false;
                if let Some(SubMenu::Storage(state)) = &mut self.sub_menu {
                    state.inventory = Some(inv.clone());
                    state.clamp_selection();
                }
                self.storage = Some(inv);
                self.persist_cache();
            }
            PaliaEvent::Fishing(FishingEvent::Catch(catch)) => {
                self.fishing_log.insert(0, catch.clone());
                if let Some(SubMenu::Fishing(state)) = &mut self.sub_menu {
                    state.push_event(catch);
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
                ..FishingState::default()
            }),
            Storage => SubMenu::Storage(StorageState {
                inventory: self.storage.clone(),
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
        let state = StorageState {
            inventory: Some(inventory),
            ..StorageState::default()
        };

        let names: Vec<&str> = state
            .filtered_items()
            .unwrap()
            .iter()
            .map(|(item, _)| item.display_name())
            .collect();

        assert_eq!(names, ["Apple", "Carrot", "Zucchini"]);
    }

    #[test]
    fn selection_moves_within_bounds() {
        let inventory = Inventory::from(HashMap::from([
            (Item::new("Apple", None), (2, 0)),
            (Item::new("Carrot", None), (1, 0)),
        ]));
        let mut state = StorageState {
            inventory: Some(inventory),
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
        let mut state = StorageState {
            inventory: Some(inventory),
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
        let mut app = App {
            sub_menu: Some(SubMenu::Storage(StorageState {
                inventory: Some(Inventory::from(items)),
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
        let mut state = StorageState {
            inventory: Some(inventory),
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
        let mut state = StorageState {
            inventory: Some(inventory),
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
    fn fishing_log_anchors_at_top_when_top_selected() {
        let mut state = FishingState::default();
        state.push_event(test_catch("First"));
        state.push_event(test_catch("Second"));

        assert_eq!(state.events[0].fish_name.as_deref(), Some("Second"));
        assert_eq!(state.selected_index, 0);
        assert_eq!(state.offset, 0);
    }

    #[test]
    fn fishing_log_preserves_selected_catch_when_scrolled() {
        let mut state = FishingState::default();
        for name in ["Oldest", "Middle", "Newest"] {
            state.push_event(test_catch(name));
        }
        state.selected_index = 2;
        state.offset = 2;

        let mut newest = test_catch("Incoming");
        newest.extra_loot.push(palia::event::ExtraLoot {
            item_name: "Coin".to_string(),
            is_starred: false,
            quantity: 2,
        });
        state.push_event(newest);

        assert_eq!(state.selected_index, 3);
        assert_eq!(state.offset, 4);
        assert_eq!(state.events[3].fish_name.as_deref(), Some("Oldest"));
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
    fn storage_events_persist_and_reload_cache() {
        let path = temp_cache_path("app-cache");
        let inventory = Inventory::from(HashMap::from([(
            Item::new("Carrot", Some("Carrot".to_string())),
            (2, 1),
        )]));

        let mut app = App::new();
        app.enable_cache(&path);
        assert!(!app.storage_is_cached);
        app.handle_event(PaliaEvent::Storage(StorageEvent::Update(inventory.clone())));
        app.handle_event(PaliaEvent::Character(Character {
            name: Some("Samjo".to_string()),
        }));
        assert!(!app.storage_is_cached);

        let mut reloaded = App::new();
        reloaded.enable_cache(&path);
        assert!(reloaded.storage_is_cached);
        assert_eq!(reloaded.storage.as_ref(), Some(&inventory));
        assert_eq!(reloaded.character_name.as_deref(), Some("Samjo"));
        fs::remove_file(path).ok();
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
        let mut app = App {
            sub_menu: Some(SubMenu::Storage(StorageState {
                inventory: Some(inventory),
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
        let mut app = App {
            sub_menu: Some(SubMenu::Storage(StorageState {
                inventory: Some(inventory),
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
        let loot_pos = screen
            .find("extra loot: 2x Coin")
            .expect("extra loot missing");
        let old_pos = screen.find("FishOld").expect("old catch missing");
        assert!(new_pos < loot_pos && loot_pos < old_pos, "{screen}");
        assert!(screen.contains("1-2 of 2"), "{screen}");
    }
}
