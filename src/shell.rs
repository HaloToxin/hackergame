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
}

pub const PROMPT: &str = "hacker@homelab:~$ ";

impl ShellState {
    pub fn new() -> Self {
        ShellState {
            lines: vec!["hackergame shell — type 'help' for commands.".to_string()],
            input: String::new(),
        }
    }

    pub fn push_char(&mut self, c: char) {
        self.input.push(c);
    }

    pub fn backspace(&mut self) {
        self.input.pop();
    }

    /// Run the current input line: echo it, execute it, clear it.
    pub fn submit(&mut self) {
        let line = std::mem::take(&mut self.input);
        self.lines.push(format!("{PROMPT}{line}"));
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return;
        }
        self.execute(trimmed);
    }

    fn execute(&mut self, cmd: &str) {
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
                self.lines.push(
                    "  (remote commands arrive with the dive loop — this shell is local only)"
                        .to_string(),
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
        shell.submit();
        shell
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
    }

    #[test]
    fn clear_empties_the_history() {
        let mut shell = typed("echo hello");
        assert!(!shell.lines.is_empty());
        for c in "clear".chars() {
            shell.push_char(c);
        }
        shell.submit();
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
