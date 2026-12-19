use crate::ui::ui;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use palia::event::PaliaEvent;
use ratatui::{Terminal, backend::Backend};
use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use crate::app::{App, SubMenu};

pub mod app;
pub mod cache;
pub mod export;
pub mod fish;
pub mod net;
pub mod ui;

fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;
    let mut app = App::new();
    app.enable_cache(cache::default_path());
    app.enable_fish_data(fish::default_path());
    let (tx, rx) = mpsc::channel();
    net::spawn(tx)?;
    ratatui::run(|terminal| run_app(terminal, &mut app, &rx))
}

/// Reads the next terminal event, working around crossterm splitting an escape
/// sequence right after its leading `ESC`.
///
/// Fast trackpad scrolling in alternate-scroll mode can deliver `ESC [ A` with
/// the `ESC` byte at the end of one tty read. Crossterm then reports a lone
/// `Esc` key and the remaining `[A` as characters (see
/// https://github.com/crossterm-rs/crossterm/issues/854). Since `Esc` closes
/// the storage menu, scrolling could close it unexpectedly. When a lone `Esc`
/// is followed immediately by `[`/`O` and an arrow final, coalesce them back
/// into the arrow key.
fn next_event(pending: &mut VecDeque<Event>, timeout: Duration) -> std::io::Result<Option<Event>> {
    const CONTINUATION_TIMEOUT: Duration = Duration::from_millis(20);

    if let Some(ev) = pending.pop_front() {
        return Ok(Some(ev));
    }
    if !event::poll(timeout)? {
        return Ok(None);
    }
    let ev = event::read()?;
    if !is_lone_esc(&ev) {
        return Ok(Some(ev));
    }

    if !event::poll(CONTINUATION_TIMEOUT)? {
        return Ok(Some(ev));
    }
    let second = event::read()?;
    let Some(prefix) = event_char(&second) else {
        pending.push_back(second);
        return Ok(Some(ev));
    };
    if prefix != '[' && prefix != 'O' {
        pending.push_back(second);
        return Ok(Some(ev));
    }
    if !event::poll(CONTINUATION_TIMEOUT)? {
        pending.push_back(second);
        return Ok(Some(ev));
    }
    let third = event::read()?;
    if let Some(code) = event_char(&third).and_then(|c| escape_final(prefix, c)) {
        return Ok(Some(Event::Key(KeyEvent::new(code, KeyModifiers::NONE))));
    }
    pending.push_back(third);
    pending.push_back(second);
    Ok(Some(ev))
}

fn is_lone_esc(ev: &Event) -> bool {
    matches!(
        ev,
        Event::Key(KeyEvent {
            code: KeyCode::Esc,
            modifiers: KeyModifiers::NONE,
            ..
        }) if ev.is_key_press()
    )
}

fn event_char(ev: &Event) -> Option<char> {
    match ev {
        Event::Key(k) if k.is_press() => match k.code {
            KeyCode::Char(c) => Some(c),
            _ => None,
        },
        _ => None,
    }
}

fn escape_final(prefix: char, final_char: char) -> Option<KeyCode> {
    match (prefix, final_char) {
        ('[' | 'O', 'A') => Some(KeyCode::Up),
        ('[' | 'O', 'B') => Some(KeyCode::Down),
        ('[' | 'O', 'C') => Some(KeyCode::Right),
        ('[' | 'O', 'D') => Some(KeyCode::Left),
        ('[' | 'O', 'H') => Some(KeyCode::Home),
        ('[' | 'O', 'F') => Some(KeyCode::End),
        _ => None,
    }
}

fn run_app<B: Backend>(
    terminal: &mut Terminal<B>,
    app: &mut App,
    rx: &Receiver<PaliaEvent>,
) -> color_eyre::Result<()>
where
    color_eyre::Report: From<B::Error>,
{
    let mut pending = VecDeque::new();
    loop {
        while let Ok(ev) = rx.try_recv() {
            app.handle_event(ev);
        }
        terminal.draw(|f| ui(f, app))?;

        let Some(ev) = next_event(&mut pending, Duration::from_millis(100))? else {
            continue;
        };
        match ev {
            Event::Key(e) if e.is_press() => {
                let character_name = app.character_name.clone();
                match &mut app.sub_menu {
                    None => match e.code {
                        KeyCode::Up => app.cursor_up(),
                        KeyCode::Down => app.cursor_down(),
                        KeyCode::Enter => app.navigate_to_selection(),
                        KeyCode::Char('q') => return Ok(()),
                        _ => {}
                    },
                    Some(SubMenu::Fishing(state)) => match e.code {
                        KeyCode::Up => state.cursor_up(),
                        KeyCode::Down => state.cursor_down(),
                        KeyCode::Esc => app.navigate_up(),
                        _ => {}
                    },
                    Some(SubMenu::Storage(state)) => {
                        let export = e.modifiers.contains(KeyModifiers::CONTROL)
                            && matches!(e.code, KeyCode::Char('e' | 'E'));
                        if export {
                            state.export_status = Some(match &state.selected_inventory() {
                                None => " No storage data to export ".to_string(),
                                Some(inventory) => {
                                    match export::export_storage(
                                        inventory,
                                        character_name.as_deref(),
                                    ) {
                                        Ok((path, rows)) => {
                                            format!(" Exported {rows} items to {} ", path.display())
                                        }
                                        Err(err) => format!(" Export failed: {err} "),
                                    }
                                }
                            });
                        } else {
                            match e.code {
                                KeyCode::Up => state.cursor_up(),
                                KeyCode::Down => state.cursor_down(),
                                KeyCode::Left => state.prev_tab(),
                                KeyCode::Right => state.next_tab(),
                                KeyCode::Backspace => {
                                    state.search_string.pop();
                                    state.clamp_selection();
                                }
                                KeyCode::Char(c) => {
                                    state.search_string.push(c);
                                    state.clamp_selection();
                                }
                                KeyCode::Esc => {
                                    if state.search_string.is_empty() {
                                        app.navigate_up();
                                    } else {
                                        state.search_string = String::new();
                                        state.clamp_selection();
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_arrow_sequence_is_coalesced() {
        assert_eq!(escape_final('[', 'A'), Some(KeyCode::Up));
        assert_eq!(escape_final('O', 'B'), Some(KeyCode::Down));
        assert_eq!(escape_final('[', 'C'), Some(KeyCode::Right));
        assert_eq!(escape_final('O', 'D'), Some(KeyCode::Left));
        assert_eq!(escape_final('[', 'Z'), None);
    }
}
