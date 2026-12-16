use enum_iterator::Sequence;
use palia::Inventory;
use palia::event::{PaliaEvent, Storage as StorageEvent};

use crate::app::MainMenuOption::{Fishing, Storage};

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

#[derive(Debug, Default, Clone, Copy)]
pub struct FishingState {}

#[derive(Debug, Clone)]
pub struct StorageState {
    pub search_string: String,
    pub inventory: Option<Inventory>,
    pub selected_index: usize,
    pub offset: usize,
}

impl Default for StorageState {
    fn default() -> Self {
        Self {
            search_string: Default::default(),
            inventory: None,
            selected_index: 0,
            offset: 0,
        }
    }
}

impl StorageState {
    pub fn filtered_items(&self) -> Option<Vec<(&String, &(i32, i32))>> {
        let search_string = Some(self.search_string.clone()).filter(|s| !s.is_empty());
        let Some(inventory) = self.inventory.as_ref() else {
            return None;
        };
        let mut filtered: Vec<(&String, &(i32, i32))> = inventory.filter(search_string).collect();
        filtered.sort_by(|(n1, (u1, s1)), (n2, (u2, s2))| {
            (u1 + s1)
                .cmp(&(u2 + s2))
                .reverse()
                .then_with(|| n1.as_str().cmp(n2.as_str()))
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
}

impl App {
    pub fn new() -> Self {
        App::default()
    }
    pub fn handle_event(&mut self, ev: PaliaEvent) {
        match ev {
            PaliaEvent::Storage(StorageEvent::Update(inv)) => {
                if let Some(SubMenu::Storage(state)) = &mut self.sub_menu {
                    state.inventory = Some(inv.clone());
                    state.clamp_selection();
                }
                self.storage = Some(inv);
            }
            PaliaEvent::Fishing(_) => {}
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
            Fishing => SubMenu::Fishing(FishingState::default()),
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

    use super::*;

    #[test]
    fn equal_totals_sort_by_name() {
        let inventory = Inventory::from(HashMap::from([
            ("Zucchini".to_string(), (2, 0)),
            ("Apple".to_string(), (1, 1)),
            ("Carrot".to_string(), (2, 0)),
        ]));
        let state = StorageState {
            inventory: Some(inventory),
            ..StorageState::default()
        };

        let names: Vec<&str> = state
            .filtered_items()
            .unwrap()
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();

        assert_eq!(names, ["Apple", "Carrot", "Zucchini"]);
    }

    #[test]
    fn selection_moves_within_bounds() {
        let inventory = Inventory::from(HashMap::from([
            ("Apple".to_string(), (2, 0)),
            ("Carrot".to_string(), (1, 0)),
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
            ("Apple".to_string(), (2, 0)),
            ("Carrot".to_string(), (1, 0)),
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
            .map(|i| (format!("Item{i:02}"), (60 - i, 0)))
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
    fn total_counts_respect_filter() {
        let inventory = Inventory::from(HashMap::from([
            ("Apple".to_string(), (2, 1)),
            ("Apricot".to_string(), (3, 4)),
            ("Carrot".to_string(), (5, 6)),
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
}
