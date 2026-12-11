//! App state: the layout, per-pane runtime state, and key handling.
//!
//! Keybindings (see `README.md` for the full list): `Ctrl-Q` quits (and
//! saves the layout). `Ctrl-W` is a prefix key — press it, then a command
//! key: `v` split side-by-side, `s` split stacked, `x` close pane, `t` cycle
//! pane content, `h`/`j`/`k`/`l` (or arrows) move focus, `>`/`<` resize
//! horizontally, `+`/`-` resize vertically, `q` quit.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;

use crate::editor::EditorState;
use crate::game::Game;
use crate::lab::Lab;
use crate::layout::{FocusDir, Layout, PaneContent, SplitDirection};
use crate::logpane::LogState;
use crate::pipe::run_pipe;
use crate::save;
use crate::shell::ShellState;
use crate::tutorial::TutorialState;

/// Fraction of the area a resize step moves (5%).
const RESIZE_STEP: f32 = 0.05;

pub struct App {
    pub layout: Layout,
    pub shells: HashMap<u32, ShellState>,
    pub logs: HashMap<u32, LogState>,
    /// One editor state per editor pane (slice 01.6).
    pub editors: HashMap<u32, EditorState>,
    /// Where scripts are saved (slice 01.6; overridable in tests).
    pub scripts_dir: PathBuf,
    /// Dive session: routing keys, the open subnet, and where the player
    /// is (homelab until they `dive`). Slice 01.2.
    pub game: Game,
    /// Tutorial progress (slice 01.7).
    pub tutorial: TutorialState,
    /// Where the game save lives (slice 01.7; overridable in tests).
    pub save_path: PathBuf,
    pub prefix_pending: bool,
    pub should_quit: bool,
    pub status: String,
    /// Area the panes occupy (set each frame by the renderer; the status
    /// bar is excluded). Used for geometric focus moves.
    pub main_area: Rect,
    /// The shard lab's running shard, if one is running (slice 02.2).
    pub lab: Option<Lab>,
}

impl App {
    pub fn new(layout: Layout) -> Self {
        let mut app = App {
            layout,
            shells: HashMap::new(),
            logs: HashMap::new(),
            editors: HashMap::new(),
            scripts_dir: crate::scripts::scripts_dir(),
            game: Game::new(),
            tutorial: TutorialState::new(),
            save_path: crate::save::save_path(),
            prefix_pending: false,
            should_quit: false,
            status: String::new(),
            main_area: Rect::new(0, 0, 80, 23),
            lab: None,
        };
        app.sync_states();
        app
    }

    /// Advance the simulation by `n` ticks (slice 02.2, #205). Called by
    /// the main loop at `crate::ticker::TICK_HZ`.
    pub fn on_ticks(&mut self, n: u32) {
        if let Some(lab) = &mut self.lab {
            lab.run(n);
        }
    }

    /// `shard-lab [seed|stop]`: run a generated shard live in the
    /// sandbox pane, or stop it. A developer preview of the engine.
    fn shard_lab(&mut self, arg: Option<&str>) -> (Vec<String>, Option<String>) {
        if arg == Some("stop") {
            return match self.lab.take() {
                Some(lab) => (
                    vec![format!("shard lab stopped — {} ran {} ticks", lab.shard.name, lab.shard.tick)],
                    Some("[lab] shard lab stopped".to_string()),
                ),
                None => (vec!["no shard lab running".to_string()], None),
            };
        }
        let seed = match arg {
            None => crate::rng::fresh_seed(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_nanos() as u64),
                0,
            ),
            Some(s) => match s.parse::<u64>() {
                Ok(seed) => seed,
                Err(_) => return (vec!["usage: shard-lab [seed|stop] — the seed is a number".to_string()], None),
            },
        };
        let shard = crate::shardgen::generate(seed);
        let lines = vec![
            format!(
                "shard lab: running {} (seed {seed}, {} nodes, {} bytes stored)",
                shard.name,
                shard.nodes.len(),
                shard.to_bytes().len()
            ),
            "cycle a pane to 'sandbox' (Ctrl-W t) to watch it — a dev preview of the shard engine".to_string(),
        ];
        let log = Some(format!("[lab] running {} (seed {seed})", shard.name));
        self.lab = Some(Lab::new(shard));
        (lines, log)
    }

    /// Push a line into every log pane (boot notes, warnings).
    pub fn announce(&mut self, line: &str) {
        for log in self.logs.values_mut() {
            log.push(line);
        }
    }

    /// Restore a loaded game and tutorial, and keep the prompts in sync
    /// with the restored location (slice 01.7).
    pub fn restore_game(&mut self, game: Game, tutorial: TutorialState) {
        self.game = game;
        self.tutorial = tutorial;
        self.sync_prompt();
    }

    /// Start the tutorial on a fresh boot: the intro and the first step
    /// go into every shell, the first step into every log (slice 01.7).
    pub fn start_tutorial(&mut self) {
        let first = self.tutorial.current_line(&self.game);
        let intro = "TUTORIAL — new here? This terminal teaches the core loop in six steps, as you do it. (`tutorial skip` dismisses it, `tutorial` shows the current step.)";
        for shell in self.shells.values_mut() {
            shell.lines.push(intro.to_string());
            if let Some(line) = &first {
                shell.lines.push(line.clone());
            }
        }
        if let Some(line) = first {
            self.announce(&line);
        }
    }

    /// Create runtime state for new panes, drop state for closed ones.
    /// State survives content cycles: switching a pane away from shell and
    /// back keeps its history.
    fn sync_states(&mut self) {
        let leaves = self.layout.leaves();
        self.shells.retain(|id, _| leaves.contains(id));
        self.logs.retain(|id, _| leaves.contains(id));
        self.editors.retain(|id, _| leaves.contains(id));
        for id in leaves {
            match self.layout.pane_content(id) {
                Some(PaneContent::Shell) => {
                    self.shells.entry(id).or_insert_with(ShellState::new);
                }
                Some(PaneContent::Log) => {
                    self.logs.entry(id).or_insert_with(LogState::new);
                }
                Some(PaneContent::Editor) => {
                    self.editors.entry(id).or_default();
                }
                _ => {}
            }
        }
    }

    /// Keep every shell's prompt in sync with the player's location.
    fn sync_prompt(&mut self) {
        let prompt = self.game.prompt();
        for shell in self.shells.values_mut() {
            shell.prompt = prompt.clone();
        }
    }

    /// Run a command submitted in a shell pane. Dive commands go to the
    /// game state (and their outcome is announced to the log panes);
    /// everything else is a local shell built-in.
    fn run_command(&mut self, shell_id: u32, cmd: &str) {
        let mut parts = cmd.split_whitespace();
        let Some(head) = parts.next() else {
            return;
        };
        let args: Vec<&str> = parts.collect();
        let (lines, log_line) = match head {
            "dive" => {
                // `dive [key] [seed]`: a bare number is a seed, not a key.
                let (key, seed) = match args.first() {
                    Some(first) if first.parse::<u64>().is_ok() => {
                        (None, first.parse::<u64>().ok())
                    }
                    Some(first) => (
                        Some(*first),
                        args.get(1).and_then(|s| s.parse::<u64>().ok()),
                    ),
                    None => (None, None),
                };
                if args.len() > 1 && seed.is_none() {
                    // Two args, and the second is not a number.
                    let out = vec!["usage: dive [key] [seed] — the seed is a number".to_string()];
                    (out, None)
                } else {
                    let out = self.game.dive(key, seed);
                    let log = self.game.subnet.as_ref().map(|subnet| {
                        format!("[dive] in subnet {} (seed {})", subnet.name, subnet.seed)
                    });
                    (out, log)
                }
            }
            "seed" => (self.game.seed_status(), None),
            "scan" => {
                let out = self.game.scan();
                let log = out
                    .first()
                    .filter(|l| l.contains("new server"))
                    .map(|l| format!("[scan] {l}"));
                (out, log)
            }
            "cd" => {
                let out = match args.first() {
                    Some(name) => self.game.move_to(name),
                    None => vec!["usage: cd <server>".to_string()],
                };
                let log = out
                    .first()
                    .filter(|l| l.starts_with("now at "))
                    .map(|l| format!("[net] {l}"));
                (out, log)
            }
            "home" => {
                let out = self.game.home();
                let log = out
                    .first()
                    .filter(|l| l.contains("jacked out"))
                    .map(|_| "[net] jacked out to the homelab".to_string());
                (out, log)
            }
            "keys" => (self.game.keys_list(), None),
            "where" => (self.game.where_am_i(), None),
            "breach" => {
                let out = self.game.breach();
                let log = out
                    .first()
                    .filter(|l| l.contains("cracked") || l.contains("lock open"))
                    .map(|l| format!("[breach] {l}"));
                (out, log)
            }
            "drain" => {
                let out = self.game.drain();
                let log = out
                    .first()
                    .filter(|l| l.starts_with("drained "))
                    .map(|l| format!("[vault] {l}"));
                (out, log)
            }
            "vault" => (self.game.vault_status(), None),
            "trace" => (self.game.trace_status(), None),
            "balance" => (self.game.balance(), None),
            "uptime" => (self.game.uptime(Instant::now()), None),
            // --- Slice 02.1: rack and shop ---
            "rack" => (self.game.rack_status(), None),
            "shop" => (self.game.shop(), None),
            "buy" => {
                let out = match args.first() {
                    Some(id) => self.game.buy(id),
                    None => vec!["usage: buy <id> — 'shop' lists what's for sale".to_string()],
                };
                let log = out
                    .first()
                    .filter(|l| l.starts_with("bought "))
                    .map(|l| format!("[shop] {}", l.split(" — ").next().unwrap_or(l)));
                (out, log)
            }
            "install" => {
                let slot = args.get(1).map(|s| s.parse::<usize>());
                let out = match (args.first(), slot) {
                    (None, _) | (_, Some(Err(_))) => {
                        vec!["usage: install <id> [slot] — the slot is a number, 1 to 6".to_string()]
                    }
                    (Some(id), slot) => self.game.install(id, slot.map(|s| s.unwrap())),
                };
                let log = out
                    .first()
                    .filter(|l| l.starts_with("installed "))
                    .map(|l| format!("[rack] {l}"));
                (out, log)
            }
            "uninstall" => {
                let out = match args.first().map(|s| s.parse::<usize>()) {
                    Some(Ok(slot)) => self.game.uninstall(slot),
                    _ => vec!["usage: uninstall <slot> — the slot is a number, 1 to 6".to_string()],
                };
                let log = out
                    .first()
                    .filter(|l| l.starts_with("pulled "))
                    .map(|l| format!("[rack] {l}"));
                (out, log)
            }
            "pipe" => {
                let src = cmd["pipe".len()..].trim();
                if src.is_empty() {
                    (
                        vec![
                            "usage: pipe <program> — e.g. pipe servers | count".to_string(),
                            "  sources: servers, vaults, wallet, trace".to_string(),
                            "  transforms: grep, where, count, take, sort".to_string(),
                            "  actions (alone): breach, drain".to_string(),
                        ],
                        None,
                    )
                } else {
                    match run_pipe(&mut self.game, src) {
                        Ok(run) => {
                            let shown: String = src.chars().take(40).collect();
                            let log = Some(format!(
                                "[pipe] {shown} — fuel {}, noise {}",
                                run.fuel, run.noise
                            ));
                            (run.lines, log)
                        }
                        Err(e) => (vec![e.to_string()], None),
                    }
                }
            }
            // --- Slice 01.6: scripts ---
            "edit" => {
                let out = match args.first() {
                    None => vec!["usage: edit <name> — e.g. edit recon".to_string()],
                    Some(raw) => match crate::scripts::normalize_name(raw) {
                        Err(e) => vec![e],
                        Ok(name) => {
                            // Load first (owned result), then switch the pane.
                            let existing =
                                crate::scripts::load_script(&self.scripts_dir, &name).ok();
                            self.layout.set_focused_content(PaneContent::Editor);
                            self.sync_states();
                            if let Some(ed) = self.editors.get_mut(&shell_id) {
                                match existing {
                                    Some(text) => *ed = EditorState::load(&name, &text),
                                    None => {
                                        *ed = EditorState::new();
                                        ed.filename = Some(name.clone());
                                    }
                                }
                            }
                            vec![format!(
                                "opened {name} in the editor — type to write, Ctrl-S saves"
                            )]
                        }
                    },
                };
                (out, None)
            }
            "scripts" => {
                let listed = crate::scripts::list_scripts(&self.scripts_dir);
                let lines = if listed.is_empty() {
                    vec!["no scripts saved yet — 'edit <name>' to write one".to_string()]
                } else {
                    let mut lines = vec!["scripts in the homelab:".to_string()];
                    for (name, n) in listed {
                        lines.push(format!(
                            "  {name} — {n} line{}",
                            if n == 1 { "" } else { "s" }
                        ));
                    }
                    lines
                };
                (lines, None)
            }
            "run" => match args.first() {
                None => (
                    vec!["usage: run <name> — e.g. run recon".to_string()],
                    None,
                ),
                Some(raw) => match crate::scripts::load_script(&self.scripts_dir, raw) {
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => (
                        vec![format!(
                            "no script named {raw} — 'scripts' lists what you have"
                        )],
                        None,
                    ),
                    Err(e) => (vec![format!("could not read {raw}: {e}")], None),
                    Ok(source) => match run_pipe(&mut self.game, &source) {
                        Ok(run) => {
                            let log = Some(format!(
                                "[script] ran {raw} — fuel {}, noise {}",
                                run.fuel, run.noise
                            ));
                            (run.lines, log)
                        }
                        Err(e) => (vec![e.to_string()], None),
                    },
                },
            },
            "compile" => match args.first() {
                None => (
                    vec!["usage: compile <name> — checks a script without running it".to_string()],
                    None,
                ),
                Some(raw) => match crate::scripts::load_script(&self.scripts_dir, raw) {
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => (
                        vec![format!(
                            "no script named {raw} — 'scripts' lists what you have"
                        )],
                        None,
                    ),
                    Err(e) => (vec![format!("could not read {raw}: {e}")], None),
                    Ok(source) => match crate::pipe::compile_source(&source) {
                        Ok(program) => (
                            vec![format!(
                                "{raw} compiles clean — {} instructions",
                                program.instrs.len()
                            )],
                            None,
                        ),
                        Err(e) => (vec![e.to_string()], None),
                    },
                },
            },
            "manual" => (crate::manual::manual_lines(), None),
            // --- Slice 02.2: shard engine preview ---
            "shard-lab" => self.shard_lab(args.first().copied()),
            // --- Slice 01.7: save and tutorial ---
            "save" => {
                let path = self.save_path.clone();
                match save::save_game_to(&self.game, &self.tutorial, &path) {
                    Ok(()) => {
                        let dive_note = if let Some(subnet) = &self.game.subnet {
                            format!("subnet {} (seed {})", subnet.name, subnet.seed)
                        } else if let Some(parked) = &self.game.parked {
                            format!("subnet {} parked (seed {})", parked.name, parked.seed)
                        } else {
                            "no dive open".to_string()
                        };
                        (
                            vec![format!(
                                "saved — wallet {} credits, {}; {}",
                                self.game.credits,
                                dive_note,
                                path.display()
                            )],
                            Some("[save] progress saved".to_string()),
                        )
                    }
                    Err(e) => (vec![format!("could not save: {e}")], None),
                }
            }
            "tutorial" => {
                let out = match args.first().copied() {
                    Some("skip") => {
                        self.tutorial.skip();
                        vec![
                            "tutorial dismissed — `tutorial restart` brings it back."
                                .to_string(),
                        ]
                    }
                    Some("restart") => {
                        self.tutorial.restart();
                        vec![self.tutorial.current_line(&self.game).unwrap_or_else(|| {
                            "tutorial is done.".to_string()
                        })]
                    }
                    Some(other) => vec![format!(
                        "usage: tutorial [skip|restart] — unknown option '{other}'"
                    )],
                    None => match self.tutorial.current_line(&self.game) {
                        Some(line) => vec![line],
                        None => vec![
                            "tutorial complete — `tutorial restart` runs it again.".to_string(),
                        ],
                    },
                };
                (out, None)
            }
            _ => {
                if let Some(shell) = self.shells.get_mut(&shell_id) {
                    shell.execute_local(cmd);
                }
                return;
            }
        };
        // Collapse check: the client is event-driven, so a collapse
        // (Trace 100% or window run out) lands the moment the player acts.
        let mut lines = lines;
        let mut log_line = log_line;
        let collapse = self.game.tick(Instant::now());
        if !collapse.is_empty() {
            if let Some(first) = collapse.first() {
                log_line = Some(format!("[collapse] {first}"));
            }
            lines.extend(collapse);
        }
        // Tutorial (slice 01.7): the player's own actions advance it;
        // the next step is shown in the shell and announced to the log.
        let tutorial_line = self.tutorial.note_lines(&self.game, &lines);
        if let Some(next) = &tutorial_line {
            lines.push(next.clone());
        }
        if let Some(shell) = self.shells.get_mut(&shell_id) {
            for line in lines {
                shell.lines.push(line);
            }
        }
        if let Some(log) = log_line {
            self.announce(&log);
        }
        if let Some(tut) = tutorial_line {
            self.announce(&tut);
        }
        self.sync_prompt();
    }

    /// Compile-check the focused editor pane, if the focus is on one.
    /// The result lands in the editor's message line.
    fn compile_check_focused_editor(&mut self) {
        if self.layout.focused_content() != Some(PaneContent::Editor) {
            return;
        }
        let id = self.layout.focused;
        if let Some(ed) = self.editors.get_mut(&id) {
            let _ = ed.compile_check();
        }
    }

    /// Save the focused editor pane, if the focus is on one.
    /// Reports the outcome on the status bar.
    fn save_focused_editor(&mut self) {
        if self.layout.focused_content() != Some(PaneContent::Editor) {
            return;
        }
        let id = self.layout.focused;
        let dir = self.scripts_dir.clone();
        if let Some(ed) = self.editors.get_mut(&id) {
            match ed.save(&dir) {
                Ok(_) => {
                    self.status = format!(
                        "saved {}",
                        ed.filename.clone().unwrap_or_default()
                    );
                }
                Err(e) => self.status = e,
            }
        }
    }

    fn focused_height(&self) -> usize {
        self.layout
            .leaf_rects(self.main_area)
            .iter()
            .find(|(id, _)| *id == self.layout.focused)
            .map(|(_, r)| r.height as usize)
            .unwrap_or(24)
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        // Quit keys work everywhere, prefix or not.
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('q') | KeyCode::Char('c') => {
                    self.should_quit = true;
                    return;
                }
                KeyCode::Char('w') => {
                    self.prefix_pending = true;
                    self.status = "Ctrl-W …".to_string();
                    return;
                }
                // Ctrl-S saves the focused editor pane (slice 01.6).
                // Ctrl-E compile-checks it. Anywhere else they do nothing.
                KeyCode::Char('s') => {
                    self.save_focused_editor();
                    return;
                }
                KeyCode::Char('e') => {
                    self.compile_check_focused_editor();
                    return;
                }
                _ => {}
            }
        }
        if key.code == KeyCode::Esc {
            self.prefix_pending = false;
            self.status.clear();
            return;
        }
        if self.prefix_pending {
            self.prefix_pending = false;
            self.handle_prefix_key(key);
            return;
        }
        self.handle_pane_key(key);
    }

    fn handle_prefix_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('v') => {
                let id = self.layout.split_focused(SplitDirection::LeftRight);
                self.sync_states();
                self.status = format!("split → pane #{id}");
            }
            KeyCode::Char('s') => {
                let id = self.layout.split_focused(SplitDirection::TopBottom);
                self.sync_states();
                self.status = format!("split → pane #{id}");
            }
            KeyCode::Char('x') => {
                let closing = self.layout.focused;
                if self.layout.close_focused() {
                    self.sync_states();
                    self.status = format!("closed pane #{closing}");
                } else {
                    self.status = "cannot close the last pane".to_string();
                }
            }
            KeyCode::Char('t') => {
                self.layout.cycle_focused_content();
                self.sync_states();
                let name = self
                    .layout
                    .focused_content()
                    .map(|c| c.name())
                    .unwrap_or("?");
                self.status = format!("pane #{} is now {name}", self.layout.focused);
            }
            KeyCode::Char('h') | KeyCode::Left => {
                self.layout.move_focus(FocusDir::Left, self.main_area);
            }
            KeyCode::Char('j') | KeyCode::Down => {
                self.layout.move_focus(FocusDir::Down, self.main_area);
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.layout.move_focus(FocusDir::Up, self.main_area);
            }
            KeyCode::Char('l') | KeyCode::Right => {
                self.layout.move_focus(FocusDir::Right, self.main_area);
            }
            KeyCode::Char('>') => {
                if !self.layout.resize_focused(SplitDirection::LeftRight, RESIZE_STEP) {
                    self.status = "nothing to resize that way".to_string();
                }
            }
            KeyCode::Char('<') => {
                if !self
                    .layout
                    .resize_focused(SplitDirection::LeftRight, -RESIZE_STEP)
                {
                    self.status = "nothing to resize that way".to_string();
                }
            }
            KeyCode::Char('+') | KeyCode::Char('=') => {
                if !self.layout.resize_focused(SplitDirection::TopBottom, RESIZE_STEP) {
                    self.status = "nothing to resize that way".to_string();
                }
            }
            KeyCode::Char('-') => {
                if !self
                    .layout
                    .resize_focused(SplitDirection::TopBottom, -RESIZE_STEP)
                {
                    self.status = "nothing to resize that way".to_string();
                }
            }
            KeyCode::Char('q') => {
                self.should_quit = true;
            }
            _ => {
                self.status = "unknown Ctrl-W command".to_string();
            }
        }
    }

    fn handle_pane_key(&mut self, key: KeyEvent) {
        let focused = self.layout.focused;
        match self.layout.focused_content() {
            Some(PaneContent::Shell) => {
                match key.code {
                    KeyCode::Char(c)
                        if !key.modifiers.contains(KeyModifiers::CONTROL)
                            && !key.modifiers.contains(KeyModifiers::ALT) =>
                    {
                        if let Some(shell) = self.shells.get_mut(&focused) {
                            shell.push_char(c);
                        }
                    }
                    KeyCode::Backspace => {
                        if let Some(shell) = self.shells.get_mut(&focused) {
                            shell.backspace();
                        }
                    }
                    KeyCode::Enter => {
                        let cmd = self
                            .shells
                            .get_mut(&focused)
                            .and_then(|shell| shell.submit());
                        if let Some(cmd) = cmd {
                            self.run_command(focused, &cmd);
                        }
                    }
                    _ => {}
                }
            }
            Some(PaneContent::Log) => {
                let height = self.focused_height();
                let Some(log) = self.logs.get_mut(&focused) else {
                    return;
                };
                match key.code {
                    KeyCode::Up | KeyCode::Char('k') => log.scroll_up(),
                    KeyCode::Down | KeyCode::Char('j') => log.scroll_down(height),
                    _ => {}
                }
            }
            Some(PaneContent::Editor) => {
                let height = self.focused_height();
                let Some(ed) = self.editors.get_mut(&focused) else {
                    return;
                };
                match key.code {
                    KeyCode::Char(c)
                        if !key.modifiers.contains(KeyModifiers::CONTROL)
                            && !key.modifiers.contains(KeyModifiers::ALT) =>
                    {
                        ed.insert_char(c);
                    }
                    KeyCode::Tab => ed.insert_tab(),
                    KeyCode::Backspace => ed.backspace(),
                    KeyCode::Delete => ed.delete_char(),
                    KeyCode::Enter => ed.newline(),
                    KeyCode::Up => ed.move_up(),
                    KeyCode::Down => ed.move_down(),
                    KeyCode::Left => ed.move_left(),
                    KeyCode::Right => ed.move_right(),
                    KeyCode::Home => ed.move_home(),
                    KeyCode::End => ed.move_end(),
                    _ => {}
                }
                // Keep the cursor on screen; the last row is the
                // message/hint line.
                ed.ensure_cursor_visible(height.saturating_sub(1).max(1));
            }
            // Sandbox is still a stub: no keys yet.
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn ctrl(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::CONTROL)
    }

    fn prefix(app: &mut App) {
        app.handle_key(ctrl(KeyCode::Char('w')));
        assert!(app.prefix_pending);
    }

    #[test]
    fn prefix_split_creates_a_pane() {
        let mut app = App::new(Layout::new());
        prefix(&mut app);
        app.handle_key(key(KeyCode::Char('v')));
        assert_eq!(app.layout.leaves(), vec![1, 2]);
        assert!(!app.prefix_pending);
    }

    #[test]
    fn prefix_close_removes_the_focused_pane() {
        let mut app = App::new(Layout::default_dashboard());
        app.handle_key(key(KeyCode::Char('x'))); // no prefix: ignored
        assert_eq!(app.layout.leaves(), vec![1, 2]);
        prefix(&mut app);
        app.handle_key(key(KeyCode::Char('x')));
        assert_eq!(app.layout.leaves(), vec![2]);
    }

    #[test]
    fn prefix_cycle_changes_content_and_keeps_shell_history() {
        let mut app = App::new(Layout::new());
        for c in "echo hi".chars() {
            app.handle_key(key(KeyCode::Char(c)));
        }
        app.handle_key(key(KeyCode::Enter));
        assert!(app.shells[&1].lines.iter().any(|l| l.contains("echo hi")));
        prefix(&mut app);
        app.handle_key(key(KeyCode::Char('t'))); // shell -> log
        assert_eq!(app.layout.focused_content(), Some(PaneContent::Log));
        prefix(&mut app);
        app.handle_key(key(KeyCode::Char('t'))); // log -> map
        assert_eq!(app.layout.focused_content(), Some(PaneContent::Map));
        prefix(&mut app);
        app.handle_key(key(KeyCode::Char('t'))); // map -> sandbox
        prefix(&mut app);
        app.handle_key(key(KeyCode::Char('t'))); // sandbox -> editor
        prefix(&mut app);
        app.handle_key(key(KeyCode::Char('t'))); // editor -> shell
        assert_eq!(
            app.layout.focused_content(),
            Some(PaneContent::Shell)
        );
        // Shell history survived the round trip.
        assert!(app.shells[&1].lines.iter().any(|l| l.contains("echo hi")));
    }

    #[test]
    fn ctrl_q_quits_and_ctrl_w_prefix_quits() {
        let mut app = App::new(Layout::new());
        app.handle_key(ctrl(KeyCode::Char('q')));
        assert!(app.should_quit);

        let mut app = App::new(Layout::new());
        prefix(&mut app);
        app.handle_key(key(KeyCode::Char('q')));
        assert!(app.should_quit);
    }

    #[test]
    fn esc_cancels_a_pending_prefix() {
        let mut app = App::new(Layout::new());
        prefix(&mut app);
        app.handle_key(key(KeyCode::Esc));
        assert!(!app.prefix_pending);
        app.handle_key(key(KeyCode::Char('v')));
        assert_eq!(app.layout.leaves(), vec![1]); // typed into the shell
    }

    #[test]
    fn shell_typing_goes_to_the_focused_shell() {
        let mut app = App::new(Layout::new());
        for c in "help".chars() {
            app.handle_key(key(KeyCode::Char(c)));
        }
        app.handle_key(key(KeyCode::Enter));
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains("commands:")));
    }

    #[test]
    fn log_pane_scrolls_with_j_and_k() {
        let mut app = App::new(Layout::default_dashboard());
        // Shrink the area so the 4-line log has something to scroll.
        app.main_area = Rect::new(0, 0, 80, 3);
        app.layout.focused = 2; // the log pane
        app.handle_key(key(KeyCode::Char('j')));
        assert_eq!(app.logs[&2].scroll, 1);
        app.handle_key(key(KeyCode::Char('k')));
        assert_eq!(app.logs[&2].scroll, 0);
    }

    #[test]
    fn prefix_focus_move_changes_the_focused_pane() {
        let mut app = App::new(Layout::default_dashboard());
        assert_eq!(app.layout.focused, 1);
        prefix(&mut app);
        app.handle_key(key(KeyCode::Char('l')));
        assert_eq!(app.layout.focused, 2);
    }

    fn type_command(app: &mut App, cmd: &str) {
        for c in cmd.chars() {
            app.handle_key(key(KeyCode::Char(c)));
        }
        app.handle_key(key(KeyCode::Enter));
    }

    #[test]
    fn typing_dive_opens_the_subnet_and_changes_the_prompt() {
        let mut app = App::new(Layout::new());
        type_command(&mut app, "dive");
        assert!(app.game.subnet.is_some());
        assert_eq!(app.game.location_name(), "edge-gw");
        assert_eq!(app.shells[&1].prompt, "hacker@edge-gw:~$ ");
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains("accepted")));
    }

    #[test]
    fn typing_scan_discovers_neighbours_and_announces_to_log() {
        let mut app = App::new(Layout::default_dashboard());
        type_command(&mut app, "dive");
        type_command(&mut app, "scan");
        let root_degree = app.game.subnet.as_ref().unwrap().servers[0].neighbours.len();
        assert_eq!(
            app.game.subnet.as_ref().unwrap().discovered.len(),
            1 + root_degree
        );
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains("new server")));
        assert!(app.logs[&2]
            .lines
            .iter()
            .any(|l| l.contains("[scan]")));
    }

    #[test]
    fn typing_cd_to_undiscovered_server_is_refused() {
        let mut app = App::new(Layout::new());
        type_command(&mut app, "dive");
        let vault_name = app
            .game
            .subnet
            .as_ref()
            .unwrap()
            .servers
            .iter()
            .find_map(|s| s.vault.as_ref().map(|_| s.name.clone()))
            .expect("a vault server");
        type_command(&mut app, &format!("cd {vault_name}"));
        assert_eq!(app.game.location_name(), "edge-gw");
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains("undiscovered")));
    }

    #[test]
    fn typing_cd_moves_and_home_returns_to_homelab() {
        let mut app = App::new(Layout::new());
        type_command(&mut app, "dive");
        type_command(&mut app, "scan");
        let child = app.game.subnet.as_ref().unwrap().servers[0].neighbours[0];
        let name = app.game.subnet.as_ref().unwrap().servers[child]
            .name
            .clone();
        type_command(&mut app, &format!("cd {name}"));
        assert_eq!(app.game.location_name(), name);
        assert_eq!(app.shells[&1].prompt, format!("hacker@{name}:~$ "));
        type_command(&mut app, "home");
        assert!(app.game.at_homelab());
        assert_eq!(app.shells[&1].prompt, "hacker@homelab:~$ ");
        type_command(&mut app, "dive");
        // Back where we were: discovery survived.
        assert_eq!(app.game.location_name(), name);
    }

    #[test]
    fn typing_keys_and_where_report_game_state() {
        let mut app = App::new(Layout::new());
        type_command(&mut app, "keys");
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains("DF-LOW-7F3A")));
        type_command(&mut app, "where");
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains("homelab")));
    }

    #[test]
    fn typing_breach_and_drain_pays_the_wallet_and_announces_to_log() {
        let mut app = App::new(Layout::default_dashboard());
        type_command(&mut app, "dive");
        // Walk to the first vault via its parent chain, scanning as we go.
        let (vault_name, stages, credits) = {
            let subnet = app.game.subnet.as_ref().unwrap();
            subnet
                .servers
                .iter()
                .find_map(|s| {
                    s.vault
                        .as_ref()
                        .map(|v| (s.name.clone(), v.stages_total, v.credits))
                })
                .expect("a vault server")
        };
        let parents = {
            // Parent chain from the entry: BFS over the server graph.
            let subnet = app.game.subnet.as_ref().unwrap();
            let target = subnet.find_by_name(&vault_name).unwrap();
            let mut prev: std::collections::HashMap<usize, usize> =
                std::collections::HashMap::new();
            let mut queue = std::collections::VecDeque::new();
            prev.insert(0, 0);
            queue.push_back(0);
            while let Some(n) = queue.pop_front() {
                if n == target {
                    break;
                }
                for &nb in &subnet.servers[n].neighbours {
                    if let std::collections::hash_map::Entry::Vacant(e) = prev.entry(nb) {
                        e.insert(n);
                        queue.push_back(nb);
                    }
                }
            }
            let mut path = vec![target];
            let mut n = target;
            while n != 0 {
                n = prev[&n];
                path.push(n);
            }
            path.reverse();
            path.into_iter()
                .skip(1)
                .map(|i| subnet.servers[i].name.clone())
                .collect::<Vec<_>>()
        };
        for next in &parents {
            type_command(&mut app, "scan");
            type_command(&mut app, &format!("cd {next}"));
        }
        type_command(&mut app, "vault");
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains(&format!("lock 0/{stages}"))));
        type_command(&mut app, "drain");
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains("still locked")));
        for _ in 0..stages {
            type_command(&mut app, "breach");
        }
        type_command(&mut app, "drain");
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains(&format!("drained {credits} credits"))));
        assert_eq!(app.game.credits, credits);
        type_command(&mut app, "balance");
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains(&format!("wallet: {credits} credits"))));
        assert!(app.logs[&2]
            .lines
            .iter()
            .any(|l| l.contains(&format!("[vault] drained {credits} credits"))));
    }

    #[test]
    fn typing_trace_and_uptime_show_state_without_a_countdown() {
        let mut app = App::new(Layout::new());
        type_command(&mut app, "trace");
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains("no dive active")));
        type_command(&mut app, "dive");
        type_command(&mut app, "trace");
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains("trace 0% (quiet)")));
        type_command(&mut app, "uptime");
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains("est. remaining")));
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains("an estimate, not a countdown")));
    }

    #[test]
    fn typing_scan_spam_collapses_the_dive_and_keeps_the_wallet() {
        let mut app = App::new(Layout::default_dashboard());
        type_command(&mut app, "dive");
        // Walk to the first vault and drain it, whatever the subnet is.
        let (vault_name, stages, credits) = {
            let subnet = app.game.subnet.as_ref().unwrap();
            subnet
                .servers
                .iter()
                .find_map(|s| {
                    s.vault
                        .as_ref()
                        .map(|v| (s.name.clone(), v.stages_total, v.credits))
                })
                .expect("a vault server")
        };
        let route = {
            let subnet = app.game.subnet.as_ref().unwrap();
            let target = subnet.find_by_name(&vault_name).unwrap();
            let mut prev: std::collections::HashMap<usize, usize> =
                std::collections::HashMap::new();
            let mut queue = std::collections::VecDeque::new();
            prev.insert(0, 0);
            queue.push_back(0);
            while let Some(n) = queue.pop_front() {
                if n == target {
                    break;
                }
                for &nb in &subnet.servers[n].neighbours {
                    if let std::collections::hash_map::Entry::Vacant(e) = prev.entry(nb) {
                        e.insert(n);
                        queue.push_back(nb);
                    }
                }
            }
            let mut path = vec![target];
            let mut n = target;
            while n != 0 {
                n = prev[&n];
                path.push(n);
            }
            path.reverse();
            path.into_iter()
                .skip(1)
                .map(|i| subnet.servers[i].name.clone())
                .collect::<Vec<_>>()
        };
        for next in &route {
            type_command(&mut app, "scan");
            type_command(&mut app, &format!("cd {next}"));
        }
        for _ in 0..stages {
            type_command(&mut app, "breach");
        }
        type_command(&mut app, "drain");
        assert_eq!(app.game.credits, credits);
        for _ in 0..25 {
            type_command(&mut app, "scan");
            if app.game.subnet.is_none() {
                break;
            }
        }
        assert!(app.game.subnet.is_none());
        assert!(app.game.parked.is_none());
        assert_eq!(app.game.credits, credits);
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains("COLLAPSE")));
        assert!(app.logs[&2]
            .lines
            .iter()
            .any(|l| l.contains("[collapse]")));
    }

    #[test]
    fn typing_dive_with_seed_replays_and_seed_reports_it() {
        let mut app = App::new(Layout::new());
        type_command(&mut app, "dive 42");
        assert!(app.game.subnet.is_some());
        assert_eq!(app.game.subnet.as_ref().unwrap().seed, 42);
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains("(seed 42)")));
        type_command(&mut app, "seed");
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains("seed 42")));
        type_command(&mut app, "home");
        type_command(&mut app, "dive 43");
        assert_eq!(app.game.subnet.as_ref().unwrap().seed, 43);
    }

    #[test]
    fn typing_pipe_runs_a_program_and_logs_fuel() {
        let mut app = App::new(Layout::default_dashboard());
        type_command(&mut app, "dive 42");
        type_command(&mut app, "scan");
        type_command(&mut app, "pipe servers | count");
        // Seed 42: entry + 4 neighbours discovered.
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.trim() == "5"));
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains("fuel")));
        assert!(app.logs[&2]
            .lines
            .iter()
            .any(|l| l.contains("[pipe]")));
    }

    #[test]
    fn typing_pipe_with_a_typo_suggests_the_command() {
        let mut app = App::new(Layout::new());
        type_command(&mut app, "dive 42");
        type_command(&mut app, "pipe servrs | count");
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains("did you mean 'servers'?")));
    }

    #[test]
    fn typing_pipe_without_a_dive_reports_it() {
        let mut app = App::new(Layout::new());
        type_command(&mut app, "pipe servers | count");
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains("no dive active")));
        type_command(&mut app, "pipe wallet");
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.trim() == "0"));
    }

    #[test]
    fn closing_a_pane_drops_its_state() {
        let mut app = App::new(Layout::default_dashboard());
        assert!(app.logs.contains_key(&2));
        app.layout.focused = 2;
        prefix(&mut app);
        app.handle_key(key(KeyCode::Char('x')));
        assert!(!app.logs.contains_key(&2));
    }

    // --- Slice 02.2: shard engine preview ---

    #[test]
    fn shard_lab_runs_on_ticks_and_stops() {
        let mut app = App::new(Layout::default_dashboard());
        app.on_ticks(5); // nothing running: a no-op
        type_command(&mut app, "shard-lab 7");
        let name = app.lab.as_ref().expect("lab running").shard.name.clone();
        assert!(app.shells[&1].lines.iter().any(|l| l.contains(&name) && l.contains("seed 7")));
        assert!(app.logs[&2].lines.iter().any(|l| l.contains("[lab] running")));
        app.on_ticks(40);
        assert_eq!(app.lab.as_ref().unwrap().shard.tick, 40);
        assert_eq!(app.lab.as_ref().unwrap().lines.len(), 2);
        type_command(&mut app, "shard-lab stop");
        assert!(app.lab.is_none());
        assert!(app.shells[&1].lines.iter().any(|l| l.contains("ran 40 ticks")));
        type_command(&mut app, "shard-lab stop");
        assert!(app.shells[&1].lines.iter().any(|l| l == "no shard lab running"));
        type_command(&mut app, "shard-lab seven");
        assert!(app.shells[&1].lines.iter().any(|l| l.starts_with("usage: shard-lab")));
    }

    // --- Slice 01.7: save and tutorial ---

    #[test]
    fn typing_save_writes_a_save_file_that_reloads() {
        let mut app = App::new(Layout::default_dashboard());
        app.save_path = std::env::temp_dir()
            .join(format!("hackergame-app-save-{}.json", std::process::id()));
        type_command(&mut app, "dive 42");
        type_command(&mut app, "scan");
        type_command(&mut app, "save");
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains("saved — wallet")));
        assert!(app.logs.values().any(|log| log
            .lines
            .iter()
            .any(|l| l.contains("[save] progress saved"))));
        let data = crate::save::load_game_from(&app.save_path)
            .expect("load")
            .expect("save present");
        let (loaded, _) = crate::save::game_from_save(&data).expect("rebuild");
        assert_eq!(loaded.subnet.as_ref().unwrap().seed, 42);
        assert!(loaded.subnet.as_ref().unwrap().discovered.len() > 1);
        let _ = std::fs::remove_file(&app.save_path);
    }

    #[test]
    fn the_tutorial_advances_as_you_play_the_loop() {
        let mut app = App::new(Layout::new());
        assert!(app.tutorial.is_active());
        assert_eq!(app.tutorial.step, 0);
        type_command(&mut app, "dive 42");
        assert_eq!(app.tutorial.step, 1);
        type_command(&mut app, "scan");
        assert_eq!(app.tutorial.step, 2);
        let child = app.game.subnet.as_ref().unwrap().servers[0].neighbours[0];
        let name = app.game.subnet.as_ref().unwrap().servers[child]
            .name
            .clone();
        type_command(&mut app, &format!("cd {name}"));
        assert_eq!(app.tutorial.step, 3);
        // The next step's line is in the shell output.
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains("TUTORIAL 4/6")));
    }

    #[test]
    fn tutorial_skip_show_and_restart_work_from_the_shell() {
        let mut app = App::new(Layout::new());
        type_command(&mut app, "tutorial");
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains("TUTORIAL 1/6")));
        type_command(&mut app, "tutorial skip");
        assert!(app.tutorial.done);
        type_command(&mut app, "dive 42");
        assert_eq!(app.tutorial.step, crate::tutorial::STEP_COUNT);
        type_command(&mut app, "tutorial restart");
        assert!(!app.tutorial.done);
        assert_eq!(app.tutorial.step, 0);
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains("TUTORIAL 1/6")));
    }

    #[test]
    fn restore_game_syncs_the_prompt_to_the_loaded_location() {
        let mut game = Game::new();
        game.dive(None, Some(42));
        let mut app = App::new(Layout::new());
        assert_eq!(app.shells[&1].prompt, "hacker@homelab:~$ ");
        app.restore_game(game, TutorialState::new());
        assert_eq!(app.shells[&1].prompt, "hacker@edge-gw:~$ ");
    }

    // --- Slice 02.1: rack and shop ---

    #[test]
    fn typing_shop_buy_install_and_rack_upgrades_the_homelab() {
        let mut app = App::new(Layout::default_dashboard());
        app.game.credits = 1_200;
        type_command(&mut app, "shop");
        assert!(app.shells[&1].lines.iter().any(|l| l.contains("tensor-l3")));
        type_command(&mut app, "buy blade-r2");
        assert_eq!(app.game.credits, 800);
        assert!(app.logs[&2]
            .lines
            .iter()
            .any(|l| l.contains("[shop] bought Refurb blade")));
        type_command(&mut app, "install blade-r2 4");
        assert_eq!(app.game.rack.slots[3].unwrap().id, "blade-r2");
        assert!(app.logs[&2].lines.iter().any(|l| l.contains("[rack] installed")));
        type_command(&mut app, "rack");
        assert!(app.shells[&1]
            .lines
            .iter()
            .any(|l| l.contains("power 200 / 300 W · compute 3")));
        type_command(&mut app, "uninstall 4");
        assert!(app.game.rack.slots[3].is_none());
        assert!(app.logs[&2].lines.iter().any(|l| l.contains("[rack] pulled")));
    }

    #[test]
    fn rack_commands_explain_their_usage() {
        let mut app = App::new(Layout::new());
        type_command(&mut app, "buy");
        type_command(&mut app, "install");
        type_command(&mut app, "install fan-wall two");
        type_command(&mut app, "uninstall");
        let lines = &app.shells[&1].lines;
        assert!(lines.iter().any(|l| l.starts_with("usage: buy <id>")));
        assert_eq!(lines.iter().filter(|l| l.starts_with("usage: install")).count(), 2);
        assert!(lines.iter().any(|l| l.starts_with("usage: uninstall")));
    }

}
