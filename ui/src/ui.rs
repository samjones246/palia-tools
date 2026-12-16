use enum_iterator::all;
use ratatui::{
    Frame,
    buffer::Buffer,
    layout::Rect,
    style::{Modifier, Stylize},
    symbols::border,
    text::{Line, Text},
    widgets::{Block, List, ListState, Padding, Paragraph, Row, StatefulWidget, Widget},
};

use crate::app::{
    App, FishingState, MainMenuOption, StorageState,
    SubMenu::{Fishing, Storage},
};

pub fn ui(frame: &mut Frame, app: &mut App) {
    let title = Line::from(" Palia Tools ".bold());

    let instructions = Line::from(vec![
        " Navigate ".into(),
        "<Up>/<Down>".blue().bold(),
        " Select ".into(),
        "<Enter>".blue().bold(),
        " Quit ".into(),
        "<Q> ".blue().bold(),
    ]);

    let mut block = Block::bordered()
        .title(title.centered())
        .title_bottom(instructions.centered())
        .border_set(border::THICK)
        .padding(Padding::uniform(1));
    if app.sub_menu.is_some() {
        let back = Line::from(vec![" <- ".into(), "<Esc> ".blue().bold()]);
        block = block.title(back.left_aligned())
    }

    let area = block.inner(frame.area());
    let buf = frame.buffer_mut();
    match &mut app.sub_menu {
        None => main_menu(area, buf, app),
        Some(Fishing(state)) => fishing(area, buf, state),
        Some(Storage(state)) => storage(area, buf, state),
    }

    frame.render_widget(block, frame.area());
}

fn main_menu(area: Rect, buf: &mut Buffer, app: &mut App) {
    let items = all::<MainMenuOption>().map(|o| o.label());
    let list = List::new(items).highlight_style(Modifier::REVERSED);

    let mut state = ListState::default().with_selected(Some(app.selected_menu_index));

    StatefulWidget::render(list, area, buf, &mut state);
}

fn fishing(area: Rect, buf: &mut Buffer, state: &mut FishingState) {}

fn storage(area: Rect, buf: &mut Buffer, state: &mut StorageState) {
    let title = Line::from(if state.search_string.is_empty() {
        " type to filter ".italic().gray()
    } else {
        format!(" {} ", state.search_string).clone().blue()
    });

    let block = Block::bordered().title(title.left_aligned());

    let Some(items) = state.filtered_items() else {
        Paragraph::new(" Waiting for reader data... ".italic().gray())
            .block(block)
            .render(area, buf);
        return;
    };
    let items = items.iter().map(|(n, (u, s))| format!("{n}: {u}/{s}"));
    let list = List::new(items).block(block);

    let mut list_state = ListState::default();
    StatefulWidget::render(list, area, buf, &mut list_state);
}
