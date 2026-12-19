use enum_iterator::all;
use itertools::Itertools;
use palia::water_body::group_name;
use palia::{game_clock_from_unix, time_period};
use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Stylize},
    symbols::border,
    text::{Line, Span},
    widgets::{
        Block, List, ListItem, ListState, Padding, Paragraph, Scrollbar, ScrollbarOrientation,
        ScrollbarState, StatefulWidget, Widget,
    },
};

use crate::app::{
    App, BaitCounts, FishingState, MainMenuOption, StorageState, StorageTab,
    SubMenu::{Fishing, Storage},
};

pub fn ui(frame: &mut Frame, app: &mut App) {
    let title = match app
        .character_name
        .as_deref()
        .filter(|name| !name.is_empty())
    {
        Some(name) => format!(" Palia Tools - {name} "),
        None => " Palia Tools ".to_string(),
    };
    let title = Line::from(title.bold());
    let unix_seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs());
    let (hour, minute) = game_clock_from_unix(unix_seconds);
    let clock = Line::from(format!(" {hour:02}:{minute:02} - {} ", time_period(hour)).bold());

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
        .title(clock.right_aligned())
        .title_bottom(instructions.centered())
        .border_set(border::THICK)
        .padding(Padding::uniform(1));
    if app.sub_menu.is_some() {
        let back = Line::from(vec![" <- ".into(), "<Esc> ".blue().bold()]);
        block = block.title(back.left_aligned())
    }

    let area = block.inner(frame.area());
    let buf = frame.buffer_mut();
    let storage_is_cached = app.storage_is_cached;
    match &mut app.sub_menu {
        None => main_menu(area, buf, app),
        Some(Fishing(state)) => fishing(area, buf, state),
        Some(Storage(state)) => storage(area, buf, state, storage_is_cached),
    }

    frame.render_widget(block, frame.area());
}

fn main_menu(area: Rect, buf: &mut Buffer, app: &mut App) {
    let items = all::<MainMenuOption>().map(|o| o.label());
    let list = List::new(items).highlight_style(Modifier::REVERSED);

    let mut state = ListState::default().with_selected(Some(app.selected_menu_index));

    StatefulWidget::render(list, area, buf, &mut state);
}

fn fishing(area: Rect, buf: &mut Buffer, state: &mut FishingState) {
    let status_height = if state.bait_counts.is_some() { 2 } else { 3 };
    let [bait_area, log_area] =
        Layout::vertical([Constraint::Length(status_height), Constraint::Min(0)]).areas(area);
    bait_status(
        bait_area,
        buf,
        state.water_body_name.as_deref(),
        state.bait_counts,
    );

    let mut block = Block::bordered().title(Line::from(" Fishing Log ").bold().left_aligned());
    let list_area = block.inner(log_area);

    state.clamp_selection();
    if state.events.is_empty() {
        Paragraph::new(" No fishing events yet. ".italic().gray())
            .block(block)
            .render(log_area, buf);
        return;
    }

    let visible_rows = list_area.height as usize;
    let offset = state.normalize_offset(visible_rows);
    let mut rows: Vec<(usize, String)> = Vec::new();
    for (catch_index, catch) in state.events.iter().enumerate() {
        for line in catch.log_lines() {
            rows.push((catch_index, line));
        }
    }
    let total_rows = rows.len();

    let (first_catch, last_catch) = if total_rows == 0 || visible_rows == 0 {
        (0, 0)
    } else {
        let first_row = offset.min(total_rows - 1);
        let last_row = (offset + visible_rows).min(total_rows) - 1;
        (rows[first_row].0 + 1, rows[last_row].0 + 1)
    };
    let progress = format!(" {first_catch}-{last_catch} of {} ", state.events.len());
    block = block.title_bottom(Line::from(progress).right_aligned());

    let items = rows.into_iter().map(|(catch_index, line)| {
        let item = ListItem::new(Line::from(line));
        if catch_index == state.selected_index {
            item.style(Modifier::REVERSED)
        } else {
            item
        }
    });
    let list = List::new(items).block(block);
    let mut list_state = ListState::default().with_offset(offset);
    StatefulWidget::render(list, log_area, buf, &mut list_state);

    if total_rows > visible_rows {
        let scroll_positions = total_rows - visible_rows + 1;
        let mut scrollbar_state = ScrollbarState::new(scroll_positions)
            .viewport_content_length(visible_rows)
            .position(offset);
        let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight);
        StatefulWidget::render(scrollbar, list_area, buf, &mut scrollbar_state);
    }
}

/// Renders the current fishing location and bait counts in the status block
/// title above the fishing log. The zone is blue, worm counts pink, and
/// glow-worm counts green to match the in-game bait colors.
fn bait_status(area: Rect, buf: &mut Buffer, water_body: Option<&str>, counts: Option<BaitCounts>) {
    let mut spans = vec![" Status ".bold(), "| ".into()];
    match water_body {
        Some(id) => spans.extend([
            "Fishing in ".into(),
            Span::styled(group_name(id).to_string(), Color::LightBlue).bold(),
        ]),
        None => spans.push("Not Fishing".into()),
    }
    if let Some(counts) = counts {
        spans.extend([
            " | ".into(),
            Span::styled("Worms: ", Color::LightMagenta).bold(),
            Span::styled(counts.worms.to_string(), Color::LightMagenta).bold(),
            " | ".into(),
            Span::styled("Glow Worms: ", Color::LightGreen).bold(),
            Span::styled(counts.glow_worms.to_string(), Color::LightGreen).bold(),
        ]);
    }
    spans.push(" ".into());
    let block = Block::bordered().title(Line::from(spans).left_aligned());
    let body = if counts.is_some() {
        Line::from("")
    } else {
        Line::from(" Waiting for bag data... ".italic().gray())
    };
    Paragraph::new(body).block(block).render(area, buf);
}

fn storage(area: Rect, buf: &mut Buffer, state: &mut StorageState, cached: bool) {
    let title = Line::from(if state.search_string.is_empty() {
        " type to filter ".italic().gray()
    } else {
        format!(" {} ", state.search_string).clone().blue()
    });

    let tabs = Line::from(
        StorageTab::entries()
            .into_iter()
            .map(|tab| {
                let span = format!(" {} ", tab.name()).to_string().bold();
                let span = if tab == state.selected_tab {
                    span.black().on_white()
                } else {
                    span
                };
                span
            })
            .collect_vec(),
    );

    let block = Block::bordered().title(title.clone().left_aligned());
    let list_area = block.inner(area);

    state.clamp_selection();
    if state.inventories.is_empty() {
        Paragraph::new(" Waiting for reader data... ".italic().gray())
            .block(block)
            .render(area, buf);
        return;
    }

    let len = state.filtered_count();
    let visible_rows = list_area.height as usize;
    let offset = state.normalize_offset(len, visible_rows);
    let filtered = state.filtered_items().unwrap_or_default();
    let (start, end) = if len == 0 || visible_rows == 0 {
        (0, 0)
    } else {
        (offset.min(len - 1) + 1, (offset + visible_rows).min(len))
    };
    let progress = format!(" {start}-{end} of {len} ");
    let (unstarred, starred) = state.total_counts();
    let total = unstarred + starred;
    let counts_title = if cached {
        format!(" Cached | Total: {total} (Unstarred: {unstarred} | Starred: {starred}) ")
    } else {
        format!(" Total: {total} (Unstarred: {unstarred} | Starred: {starred}) ")
    };
    let export_title = match &state.export_status {
        Some(status) => Line::from(status.clone()),
        None => Line::from(" <Ctrl-E> export ".gray()),
    };
    let block = Block::bordered()
        .title(tabs.centered())
        .title(title.left_aligned())
        .title(Line::from(counts_title).right_aligned())
        .title_bottom(Line::from(progress).right_aligned())
        .title_bottom(export_title.left_aligned());

    let selected = (!filtered.is_empty()).then_some(state.selected_index);
    let items = filtered
        .iter()
        .map(|(item, (u, s))| format!("{}: {u}/{s}", item.display_name()));
    let list = List::new(items)
        .block(block)
        .highlight_style(Modifier::REVERSED);

    let mut list_state = ListState::default()
        .with_selected(selected)
        .with_offset(offset);
    StatefulWidget::render(list, area, buf, &mut list_state);

    if len > visible_rows {
        let scroll_positions = len - visible_rows + 1;
        let mut scrollbar_state = ScrollbarState::new(scroll_positions)
            .viewport_content_length(visible_rows)
            .position(list_state.offset());
        let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight);
        StatefulWidget::render(scrollbar, list_area, buf, &mut scrollbar_state);
    }
}
