mod app;
mod sim;
mod ui;

use std::io::{self, stdout};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};

use app::AppState;
use sim::WorldState;

fn main() -> Result<()> {
    let mut session = setup_terminal()?;
    let result = run(&mut session.terminal);
    let cleanup = session.close();
    match (result, cleanup) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(error), Ok(())) => Err(error),
        (Ok(()), Err(error)) => Err(error),
        (Err(error), Err(cleanup)) => {
            Err(error.context(format!("terminalåterställning misslyckades: {cleanup:#}")))
        }
    }
}

struct TerminalSession {
    terminal: Terminal<CrosstermBackend<io::Stdout>>,
    restored: bool,
}

impl TerminalSession {
    fn close(mut self) -> Result<()> {
        self.restored = true;
        restore_terminal(&mut self.terminal)
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        if !self.restored {
            if let Err(error) = restore_terminal(&mut self.terminal) {
                eprintln!("Terminalåterställning misslyckades: {error:#}");
            }
        }
    }
}

fn setup_terminal() -> Result<TerminalSession> {
    enable_raw_mode()?;
    let mut stdout = stdout();
    if let Err(error) = execute!(stdout, EnterAlternateScreen, EnableMouseCapture) {
        let error = anyhow!(error).context("kunde inte aktivera terminalen");
        return match restore_output(&mut stdout) {
            Ok(()) => Err(error),
            Err(cleanup) => Err(error.context(format!("återställning misslyckades: {cleanup:#}"))),
        };
    }
    match Terminal::new(CrosstermBackend::new(stdout)) {
        Ok(terminal) => Ok(TerminalSession {
            terminal,
            restored: false,
        }),
        Err(error) => {
            let error = anyhow!(error).context("kunde inte skapa terminalen");
            match restore_output(&mut io::stdout()) {
                Ok(()) => Err(error),
                Err(cleanup) => {
                    Err(error.context(format!("återställning misslyckades: {cleanup:#}")))
                }
            }
        }
    }
}

fn restore_terminal(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> Result<()> {
    let output = restore_output(terminal.backend_mut());
    let cursor = terminal.show_cursor().context("kunde inte visa markören");
    match (output, cursor) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(error), Ok(())) | (Ok(()), Err(error)) => Err(error),
        (Err(error), Err(cursor)) => Err(error.context(format!("{cursor:#}"))),
    }
}

fn restore_output(output: &mut impl io::Write) -> Result<()> {
    let mut errors = Vec::new();
    if let Err(error) = execute!(output, DisableMouseCapture) {
        errors.push(format!("musfångst: {error}"));
    }
    if let Err(error) = execute!(output, LeaveAlternateScreen) {
        errors.push(format!("alternativ skärm: {error}"));
    }
    if let Err(error) = disable_raw_mode() {
        errors.push(format!("raw mode: {error}"));
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(anyhow!("{}", errors.join("; ")))
    }
}

fn run(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> Result<()> {
    let mut world = WorldState::demo();
    let mut app = AppState::default();
    let tick_interval = Duration::from_secs(1);
    let mut next_tick = Instant::now() + tick_interval;

    loop {
        while Instant::now() >= next_tick {
            world.tick();
            next_tick += tick_interval;
        }
        terminal.draw(|frame| ui::draw(frame, &world, &mut app))?;

        if event::poll(Duration::from_millis(33))? {
            match event::read()? {
                Event::Key(key) if app.handle_key(&mut world, key) => break,
                Event::Mouse(mouse) => app.handle_mouse(&mut world, mouse),
                Event::Resize(_, _) => {
                    app.server.hitboxes = Default::default();
                    app.inventory_hitboxes.clear();
                }
                _ => {}
            }
        }
    }

    Ok(())
}
