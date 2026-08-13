//! Terminal UI: state ([`app`]), input ([`event`]), rendering ([`ui`]) and
//! the local (non-SSH) event loop.

pub mod app;
pub mod event;
pub mod theme;
pub mod ui;

use std::io::Stdout;
use std::time::Duration;

use crossterm::event::{Event, KeyEventKind};
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use crate::error::Result;
use crate::profile::Profile;
use app::App;

/// Restores the local terminal even if rendering panics or errors.
struct TerminalGuard {
    terminal: Terminal<CrosstermBackend<Stdout>>,
}

impl TerminalGuard {
    fn new() -> Result<Self> {
        enable_raw_mode()?;
        let mut stdout = std::io::stdout();
        crossterm::execute!(stdout, EnterAlternateScreen)?;
        let mut terminal = Terminal::new(CrosstermBackend::new(stdout))?;
        terminal.hide_cursor()?;
        Ok(Self { terminal })
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = crossterm::execute!(self.terminal.backend_mut(), LeaveAlternateScreen);
        let _ = self.terminal.show_cursor();
    }
}

/// Run the portfolio in the current terminal (no SSH). Blocks until the user
/// quits.
pub fn run_local(profile: Profile) -> Result<()> {
    let mut guard = TerminalGuard::new()?;
    let mut app = App::new(profile);

    guard.terminal.draw(|frame| ui::draw(frame, &mut app))?;

    while app.running {
        // Poll so Ctrl+C delivered as a signal can also stop us promptly.
        if !crossterm::event::poll(Duration::from_millis(250))? {
            continue;
        }
        let changed = match crossterm::event::read()? {
            Event::Key(key) if key.kind == KeyEventKind::Press => app.handle_key(key),
            Event::Resize(_, _) => true,
            _ => false,
        };
        if changed {
            guard.terminal.draw(|frame| ui::draw(frame, &mut app))?;
        }
    }

    Ok(())
}
