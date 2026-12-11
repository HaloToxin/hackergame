//! hackergame client — boots straight into a tiling terminal, no menus.
//!
//! Slice 01.1: boot and panes (issues #1, #2, #3, #5, #6, #7).
//! Slice 01.2: enter the subnet (issues #12, #24, #25, #28, #29, #278).
//! Slice 01.3: locks, Trace, collapse, vault, wallet (issues #30–#36,
//! #39, #95, #96, #274, #276).
//! Slice 01.4: procedural subnets (issues #27, #199).
//! Slice 01.5: language stack — the bytecode VM and Pipe (issues #110,
//! #111, #112, #189, #190, #193).
//! Slice 01.6: write and run scripts — the editor, saved scripts,
//! breach scripts, the starter manual (issues #22, #68, #69, #70,
//! #104, #105, #106, #109).
//! Slice 01.7: tutorial and persistence — the in-terminal tutorial and
//! the local game save (issues #209, #229, #277).

mod app;
mod editor;
mod features;
mod game;
mod gen;
mod lab;
mod layout;
mod logpane;
mod manual;
mod persist;
mod pipe;
mod rack;
mod rng;
mod save;
mod scripts;
mod shard;
mod shardgen;
mod shell;
mod subnet;
mod ticker;
mod tutorial;
mod ui;
mod vm;

use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use app::App;
use layout::Layout;

fn main() -> io::Result<()> {
    let (layout, boot_note) = match persist::load() {
        Ok(Some(layout)) => (layout, None),
        Ok(None) => (Layout::default_dashboard(), None),
        Err(e) => (
            Layout::default_dashboard(),
            Some(format!("[warn] saved layout unreadable ({e}); started fresh")),
        ),
    };
    let mut app = App::new(layout);
    if let Some(note) = boot_note {
        app.announce(&note);
    }
    // Slice 01.7: restore the local save when there is one. A missing
    // save starts fresh with the tutorial; a broken one warns and does
    // the same, never a crash and never a half-loaded game.
    match save::load_game() {
        Ok(Some(data)) => match save::game_from_save(&data) {
            Ok((game, tutorial)) => {
                let credits = game.credits;
                let dive_note = match (&game.subnet, &game.parked) {
                    (Some(s), _) => format!("in subnet {} (seed {})", s.name, s.seed),
                    (None, Some(p)) => {
                        format!("subnet {} parked (seed {})", p.name, p.seed)
                    }
                    (None, None) => "at the homelab".to_string(),
                };
                let tut_note = if tutorial.is_active() {
                    format!(", tutorial resumes at step {}", tutorial.step + 1)
                } else {
                    String::new()
                };
                app.restore_game(game, tutorial);
                // A dive whose window ran out while the player was away
                // collapses now, not on the next command.
                let collapse = app.game.tick(Instant::now());
                for line in &collapse {
                    app.announce(line);
                }
                app.announce(&format!(
                    "[save] loaded — wallet {credits} credits, {dive_note}{tut_note}"
                ));
            }
            Err(e) => {
                app.announce(&format!(
                    "[warn] saved game unreadable ({e}); started fresh"
                ));
                app.start_tutorial();
            }
        },
        Ok(None) => app.start_tutorial(),
        Err(e) => {
            app.announce(&format!(
                "[warn] saved game unreadable ({e}); started fresh"
            ));
            app.start_tutorial();
        }
    }

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let result = run(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    if let Err(e) = result {
        eprintln!("error: {e}");
        return Err(e);
    }
    match persist::save(&app.layout) {
        Ok(()) => println!("layout saved to {}", persist::layout_path().display()),
        Err(e) => eprintln!("warning: could not save layout: {e}"),
    }
    match save::save_game(&app.game, &app.tutorial) {
        Ok(()) => println!("game saved to {}", save::save_path().display()),
        Err(e) => eprintln!("warning: could not save game: {e}"),
    }
    Ok(())
}

fn run(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> io::Result<()> {
    // Slice 02.2: the simulation steps at a fixed rate between key
    // presses; the loop sleeps in `poll` until the next tick is due.
    let mut ticker = ticker::Ticker::new(Instant::now());
    loop {
        terminal.draw(|frame| ui::render(frame, app))?;
        if app.should_quit {
            break;
        }
        if event::poll(ticker.until_next(Instant::now()).min(Duration::from_millis(250)))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    app.handle_key(key);
                }
            }
        }
        app.on_ticks(ticker.due(Instant::now()));
    }
    Ok(())
}
