//! App state: the layout, per-pane runtime state, and key handling.
//!
//! Keybindings (see `README.md` for the full list): `Ctrl-Q` quits (and
//! saves the layout). `Ctrl-W` is a prefix key — press it, then a command
//! key: `v` split side-by-side, `s` split stacked, `x` close pane, `t` cycle
//! pane content, `h`/`j`/`k`/`l` (or arrows) move focus, `>`/`<` resize
//! horizontally, `+`/`-` resize vertically, `q` quit.

use std::collections::HashMap;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;

use crate::layout::{FocusDir, Layout, PaneContent, SplitDirection};
use crate::logpane::LogState;
use crate::shell::ShellState;

/// Fraction of the area a resize step moves (5%).
const RESIZE_STEP: f32 = 0.05;

pub struct App {
    pub layout: Layout,
    pub shells: HashMap<u32, ShellState>,
    pub logs: HashMap<u32, LogState>,
    pub prefix_pending: bool,
    pub should_quit: bool,
    pub status: String,
    /// Area the panes occupy (set each frame by the renderer; the status
    /// bar is excluded). Used for geometric focus moves.
    pub main_area: Rect,
}

impl App {
    pub fn new(layout: Layout) -> Self {
        let mut app = App {
            layout,
            shells: HashMap::new(),
            logs: HashMap::new(),
            prefix_pending: false,
            should_quit: false,
            status: String::new(),
            main_area: Rect::new(0, 0, 80, 23),
        };
        app.sync_states();
        app
    }

    /// Push a line into every log pane (boot notes, warnings).
    pub fn announce(&mut self, line: &str) {
        for log in self.logs.values_mut() {
            log.push(line);
        }
    }

    /// Create runtime state for new panes, drop state for closed ones.
    /// State survives content cycles: switching a pane away from shell and
    /// back keeps its history.
    fn sync_states(&mut self) {
        let leaves = self.layout.leaves();
        self.shells.retain(|id, _| leaves.contains(id));
        self.logs.retain(|id, _| leaves.contains(id));
        for id in leaves {
            match self.layout.pane_content(id) {
                Some(PaneContent::Shell) => {
                    self.shells.entry(id).or_insert_with(ShellState::new);
                }
                Some(PaneContent::Log) => {
                    self.logs.entry(id).or_insert_with(LogState::new);
                }
                _ => {}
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
                let Some(shell) = self.shells.get_mut(&focused) else {
                    return;
                };
                match key.code {
                    KeyCode::Char(c)
                        if !key.modifiers.contains(KeyModifiers::CONTROL)
                            && !key.modifiers.contains(KeyModifiers::ALT) =>
                    {
                        shell.push_char(c);
                    }
                    KeyCode::Backspace => shell.backspace(),
                    KeyCode::Enter => shell.submit(),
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
            // Sandbox and Editor are stubs in this slice: no keys yet.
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
        app.handle_key(key(KeyCode::Char('t'))); // log -> sandbox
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

    #[test]
    fn closing_a_pane_drops_its_state() {
        let mut app = App::new(Layout::default_dashboard());
        assert!(app.logs.contains_key(&2));
        app.layout.focused = 2;
        prefix(&mut app);
        app.handle_key(key(KeyCode::Char('x')));
        assert!(!app.logs.contains_key(&2));
    }
}
