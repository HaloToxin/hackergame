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

mod app;
mod editor;
mod game;
mod gen;
mod layout;
mod logpane;
mod manual;
mod persist;
mod pipe;
mod rng;
mod scripts;
mod shell;
mod subnet;
mod ui;
mod vm;

use std::io;
use std::time::Duration;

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
    Ok(())
}

fn run(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> io::Result<()> {
    loop {
        terminal.draw(|frame| ui::render(frame, app))?;
        if app.should_quit {
            break;
        }
        if event::poll(Duration::from_millis(250))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    app.handle_key(key);
                }
            }
        }
    }
    Ok(())
}
