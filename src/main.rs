mod app;
mod art;
mod client;
mod config;
mod files;
mod ui;

use std::io::{self, stdout, Stdout};

use app::App;
use crossterm::{
    event::{DisableBracketedPaste, EnableBracketedPaste},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};

fn main() -> io::Result<()> {
    enable_raw_mode()?;
    let mut out = stdout();
    execute!(out, EnterAlternateScreen, EnableBracketedPaste)?;
    let guard = TerminalGuard;
    let mut terminal = Terminal::new(CrosstermBackend::new(out))?;
    let result = tokio_main(&mut terminal);
    drop(terminal);
    drop(guard);
    result
}

#[tokio::main]
async fn tokio_main(terminal: &mut Terminal<CrosstermBackend<Stdout>>) -> io::Result<()> {
    App::new().run(terminal).await
}

struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(stdout(), LeaveAlternateScreen, DisableBracketedPaste);
    }
}
