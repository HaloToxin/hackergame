//! Shell pane: a local prompt with echo and a few built-ins (issue #6).
//!
//! This is a *local* shell for slice 01.1 — it runs built-in commands only.
//! Remote execution against subnets arrives with the dive loop (later
//! milestones); nothing here touches a network.

/// State for one shell pane.
#[derive(Debug, Default)]
pub struct ShellState {
    /// Output history, oldest first.
    pub lines: Vec<String>,
    /// Current input line (not yet submitted).
    pub input: String,
    /// Prompt shown before the input line; the app keeps this in sync
    /// with the player's location (homelab vs. a subnet server).
    pub prompt: String,
}

pub const PROMPT: &str = "hacker@homelab:~$ ";

impl ShellState {
    pub fn new() -> Self {
        ShellState {
            lines: vec!["hackergame shell — type 'help' for commands.".to_string()],
            input: String::new(),
            prompt: PROMPT.to_string(),
        }
    }

    pub fn push_char(&mut self, c: char) {
        self.input.push(c);
    }

    pub fn backspace(&mut self) {
        self.input.pop();
    }

    /// Run the current input line: echo it and clear it. Returns the
    /// trimmed command (None when the line was blank) so the app can route
    /// dive commands; local built-ins run through [`ShellState::execute_local`].
    pub fn submit(&mut self) -> Option<String> {
        let line = std::mem::take(&mut self.input);
        self.lines.push(format!("{}{line}", self.prompt));
        let trimmed = line.trim().to_string();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    }

    /// Run a local built-in command (help/echo/clear). Dive commands
    /// (`dive`, `seed`, `scan`, `cd`, `home`, `keys`, `where`, `breach`,
    /// `drain`, `vault`, `trace`, `balance`, `uptime`) are handled by the
    /// app, which owns the game state.
    pub fn execute_local(&mut self, cmd: &str) {
        let mut parts = cmd.split_whitespace();
        let Some(head) = parts.next() else {
            return;
        };
        match head {
            "help" => {
                self.lines.push("commands:".to_string());
                self.lines.push("  help            show this list".to_string());
                self.lines
                    .push("  echo <text>    print text back".to_string());
                self.lines
                    .push("  clear           clear the screen".to_string());
                self.lines.push("  dive [key] [seed]  open a subnet (a seed replays it)".to_string());
                self.lines.push("  seed            show the current dive's seed".to_string());
                self.lines.push("  scan            discover servers adjacent to this one".to_string());
                self.lines.push("  cd <server>     move to a discovered adjacent server".to_string());
                self.lines.push("  home            jack out to the homelab".to_string());
                self.lines.push("  keys            list routing keys held".to_string());
                self.lines.push("  where           show where you are".to_string());
                self.lines.push("  breach          crack one stage of this server's lock".to_string());
                self.lines.push("  drain           drain this server's open vault".to_string());
                self.lines.push("  vault           show this server's vault and lock".to_string());
                self.lines.push("  trace           show the subnet's Trace Threshold".to_string());
                self.lines.push("  balance         show your wallet balance".to_string());
                self.lines.push("  uptime          estimate the time left in the dive".to_string());
                self.lines.push("  rack            show your hardware rack and storage".to_string());
                self.lines.push("  shop            list hardware for sale".to_string());
                self.lines.push("  buy <id>        buy hardware into storage".to_string());
                self.lines.push("  install <id> [slot]  install hardware from storage (homelab)".to_string());
                self.lines.push("  uninstall <slot>  pull hardware back into storage (homelab)".to_string());
                self.lines.push("  pipe <program>  run a Pipe program — e.g. pipe servers | count".to_string());
                self.lines.push("  edit <name>     open a script in the editor (Ctrl-S saves)".to_string());
                self.lines.push("  scripts         list saved scripts".to_string());
                self.lines.push("  run <name>      compile and run a saved script".to_string());
                self.lines.push("  compile <name>  compile a script without running it".to_string());
                self.lines.push("  manual          the starter manual for Pipe".to_string());
                self.lines.push("  shard-lab [seed|stop]  (dev) run a shard live in the sandbox pane".to_string());
                self.lines.push("  save            save wallet, keys, dive, and tutorial progress".to_string());
                self.lines.push("  tutorial [skip|restart]  show the current tutorial step".to_string());
                self.lines.push(
                    "  (cycle a pane to 'map' with Ctrl-W t to see the subnet)".to_string(),
                );
            }
            "clear" => {
                self.lines.clear();
            }
            "echo" => {
                self.lines.push(parts.collect::<Vec<_>>().join(" "));
            }
            other => {
                self.lines
                    .push(format!("unknown command: {other} (try 'help')"));
            }
        }
    }

    /// Visible lines for a pane `height` rows tall (last lines win).
    pub fn visible(&self, height: usize) -> &[String] {
        if height == 0 || self.lines.is_empty() {
            return &[];
        }
        let start = self.lines.len().saturating_sub(height);
        &self.lines[start..]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(cmd: &str) -> ShellState {
        let mut shell = ShellState::new();
        for c in cmd.chars() {
            shell.push_char(c);
        }
        if let Some(cmd) = shell.submit() {
            shell.execute_local(&cmd);
        }
        shell
    }

    #[test]
    fn submit_returns_the_command_without_running_it() {
        let mut shell = ShellState::new();
        for c in "dive".chars() {
            shell.push_char(c);
        }
        let cmd = shell.submit();
        assert_eq!(cmd.as_deref(), Some("dive"));
        // The shell itself did not act on it: no output beyond the echo.
        assert_eq!(shell.lines.len(), 2);
    }

    #[test]
    fn submit_echoes_the_command_line() {
        let shell = typed("echo hello");
        assert_eq!(shell.lines[1], "hacker@homelab:~$ echo hello");
        assert_eq!(shell.lines[2], "hello");
        assert!(shell.input.is_empty());
    }

    #[test]
    fn help_lists_the_builtins() {
        let shell = typed("help");
        assert!(shell.lines.iter().any(|l| l.contains("echo <text>")));
        assert!(shell.lines.iter().any(|l| l.contains("clear")));
        assert!(shell.lines.iter().any(|l| l.contains("dive [key]")));
        assert!(shell.lines.iter().any(|l| l.contains("scan")));
    }

    #[test]
    fn clear_empties_the_history() {
        let mut shell = typed("echo hello");
        assert!(!shell.lines.is_empty());
        for c in "clear".chars() {
            shell.push_char(c);
        }
        if let Some(cmd) = shell.submit() {
            shell.execute_local(&cmd);
        }
        assert!(shell.lines.is_empty());
    }

    #[test]
    fn unknown_command_is_reported_not_executed() {
        let shell = typed("rm -rf /");
        assert!(shell
            .lines
            .iter()
            .any(|l| l.contains("unknown command: rm")));
    }

    #[test]
    fn backspace_removes_the_last_char() {
        let mut shell = ShellState::new();
        shell.push_char('a');
        shell.push_char('b');
        shell.backspace();
        shell.push_char('c');
        assert_eq!(shell.input, "ac");
    }

    #[test]
    fn visible_returns_the_tail() {
        let mut shell = ShellState::new();
        for i in 0..10 {
            shell.lines.push(format!("line {i}"));
        }
        let visible = shell.visible(3);
        assert_eq!(visible, ["line 7", "line 8", "line 9"]);
    }
}
