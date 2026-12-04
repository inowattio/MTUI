use crate::app::{App, AppResult};
use crate::event::{Event, EventHandler};
use crate::handler::{handle_key_events, handle_paste};
use crate::tui::render;
use crossterm::cursor::Show;
use crossterm::event::{DisableBracketedPaste, EnableBracketedPaste};
use crossterm::terminal::{self, EnterAlternateScreen, LeaveAlternateScreen, SetTitle};
use ratatui::Terminal;
use ratatui::backend::Backend;
use std::io::{self, Write as _};
use std::panic;

const SAVE_TITLE: &[u8] = b"\x1b[22;0t";
const RESTORE_TITLE: &[u8] = b"\x1b[23;0t";

#[derive(Debug)]
pub struct Tui<B: Backend> {
    terminal: Terminal<B>,
    events: EventHandler,
    title: String,
}

impl<B: Backend> Tui<B>
where
    <B as Backend>::Error: std::error::Error + Send + Sync + 'static,
{
    pub fn new(mut terminal: Terminal<B>) -> AppResult<Self> {
        terminal::enable_raw_mode()?;

        if let Err(error) = Self::enter(&mut terminal) {
            let _ = restore_terminal();
            return Err(error);
        }

        Ok(Self {
            terminal,
            events: EventHandler::new(),
            title: String::new(),
        })
    }

    fn enter(terminal: &mut Terminal<B>) -> AppResult<()> {
        let _ = io::stderr().write_all(SAVE_TITLE);
        crossterm::execute!(io::stderr(), EnterAlternateScreen, EnableBracketedPaste)?;

        let panic_hook = panic::take_hook();
        panic::set_hook(Box::new(move |panic| {
            let _ = restore_terminal();
            panic_hook(panic);
        }));

        terminal.hide_cursor()?;
        terminal.clear()?;

        Ok(())
    }

    pub fn draw(&mut self, app: &mut App) -> AppResult<()> {
        let title = window_title(&app.config.name, &app.config.display_device());
        if title != self.title {
            let _ = crossterm::execute!(io::stderr(), SetTitle(&title));
            self.title = title;
        }
        let started = crate::compat::Instant::now();
        self.terminal.draw(|frame| render(app, frame))?;
        app.last_frame = started.elapsed();
        Ok(())
    }

    pub async fn process_events(&mut self, app: &mut App) -> AppResult<()> {
        for event in self.events.nexts().await? {
            match event {
                Event::Tick => app.tick(),
                Event::Key(key_event) => handle_key_events(key_event, app),
                Event::Resize(_, _) => {}
                Event::Paste(data) => handle_paste(data, app),
            }
        }

        Ok(())
    }
}

impl<B: Backend> Drop for Tui<B> {
    fn drop(&mut self) {
        let _ = restore_terminal();
    }
}

fn restore_terminal() -> io::Result<()> {
    terminal::disable_raw_mode()?;
    crossterm::execute!(
        io::stderr(),
        Show,
        LeaveAlternateScreen,
        DisableBracketedPaste
    )?;
    let _ = io::stderr().write_all(RESTORE_TITLE);
    Ok(())
}

fn window_title(name: &str, device: &str) -> String {
    if name.is_empty() {
        format!("mtui - {device}")
    } else {
        format!("mtui - {name} - {device}")
    }
}
