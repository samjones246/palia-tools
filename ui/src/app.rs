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
}

impl Default for StorageState {
    fn default() -> Self {
        Self {
            search_string: Default::default(),
            inventory: None,
            selected_index: 0,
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

    fn filtered_count(&self) -> usize {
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

        let mut terminal = Terminal::new(TestBackend::new(40, 20)).unwrap();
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

        if let Some(SubMenu::Storage(state)) = &mut app.sub_menu {
            state.selected_index = 0;
        }
        terminal.draw(|f| crate::ui::ui(f, &mut app)).unwrap();

        let screen = screen_text(&terminal);
        assert!(
            screen.contains("Item00"),
            "list did not scroll up:\n{screen}"
        );
    }
}
