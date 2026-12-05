use enum_iterator::Sequence;
use palia::Inventory;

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
}

impl Default for StorageState {
    fn default() -> Self {
        Self {
            search_string: Default::default(),
            inventory: Some(Inventory::dummy()),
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
        filtered.sort_by(|(_, (u1, s1)), (_, (u2, s2))| (u1 + s1).cmp(&(u2 + s2)).reverse());
        Some(filtered)
    }
}

#[derive(Debug, Default)]
pub struct App {
    pub sub_menu: Option<SubMenu>,
    pub selected_menu_index: usize,
}

impl App {
    pub fn new() -> Self {
        App::default()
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
            Storage => SubMenu::Storage(StorageState::default()),
        }
    }
}
