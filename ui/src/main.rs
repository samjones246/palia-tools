use crate::ui::ui;
use color_eyre::eyre::Ok;
use crossterm::event::{self, Event, KeyCode};
use ratatui::{Terminal, backend::Backend};

use crate::app::{App, SubMenu};

pub mod app;
pub mod ui;

fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;
    let mut app = App::new();
    ratatui::run(|terminal| run_app(terminal, &mut app))
}

fn run_app<B: Backend>(terminal: &mut Terminal<B>, app: &mut App) -> color_eyre::Result<()>
where
    color_eyre::Report: From<B::Error>,
{
    loop {
        terminal.draw(|f| ui(f, app))?;
        match event::read()? {
            Event::Key(e) if e.is_press() => match &mut app.sub_menu {
                None => match e.code {
                    KeyCode::Up => app.cursor_up(),
                    KeyCode::Down => app.cursor_down(),
                    KeyCode::Enter => app.navigate_to_selection(),
                    KeyCode::Char('q') => return Ok(()),
                    _ => {}
                },
                Some(SubMenu::Fishing(_)) => match e.code {
                    KeyCode::Esc => app.navigate_up(),
                    _ => {}
                },
                Some(SubMenu::Storage(state)) => match e.code {
                    KeyCode::Backspace => {
                        state.search_string.pop();
                    }
                    KeyCode::Char(c) => state.search_string.push(c),
                    KeyCode::Esc => {
                        if state.search_string.is_empty() {
                            app.navigate_up();
                        } else {
                            state.search_string = String::new();
                        }
                    }
                    _ => {}
                },
            },
            _ => {}
        }
    }
}
