//! Log pane: a scrolling view of the persistent log buffer (issue #6).
//!
//! In this slice the log is seeded with boot lines and grows only from local
//! events. Daemon yields, node-dark notices, and other offline events arrive
//! with later slices; the scrolling and display are real now.

/// State for one log pane.
#[derive(Debug)]
pub struct LogState {
    pub lines: Vec<String>,
    /// First visible line index.
    pub scroll: usize,
}

impl LogState {
    pub fn new() -> Self {
        LogState {
            lines: vec![
                "[boot] hackergame client v0.1.0 — local mode".to_string(),
                "[net] homelab link up (air-gapped)".to_string(),
                "[log] persistent log buffer attached".to_string(),
                "[note] no daemons running yet — slice 03 wires the offline loop".to_string(),
            ],
            scroll: 0,
        }
    }

    pub fn push(&mut self, line: impl Into<String>) {
        self.lines.push(line.into());
    }

    pub fn scroll_up(&mut self) {
        self.scroll = self.scroll.saturating_sub(1);
    }

    pub fn scroll_down(&mut self, height: usize) {
        let max = self.lines.len().saturating_sub(height);
        if self.scroll < max {
            self.scroll += 1;
        }
    }

    /// The lines visible in a pane `height` rows tall.
    pub fn visible(&self, height: usize) -> &[String] {
        if height == 0 || self.lines.is_empty() {
            return &[];
        }
        let start = self.scroll.min(self.lines.len().saturating_sub(1));
        let end = (start + height).min(self.lines.len());
        &self.lines[start..end]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeded_with_boot_lines() {
        let log = LogState::new();
        assert!(log.lines.iter().any(|l| l.contains("[boot]")));
        assert!(log.lines.iter().any(|l| l.contains("air-gapped")));
    }

    #[test]
    fn scroll_down_clamps_at_the_end() {
        let mut log = LogState::new();
        for _ in 0..10 {
            log.scroll_down(2);
        }
        // 4 lines, height 2 -> max scroll is 2.
        assert_eq!(log.scroll, 2);
        assert_eq!(log.visible(2), ["[log] persistent log buffer attached", "[note] no daemons running yet — slice 03 wires the offline loop"]);
    }

    #[test]
    fn scroll_up_clamps_at_zero() {
        let mut log = LogState::new();
        log.scroll_down(2);
        log.scroll_up();
        log.scroll_up();
        log.scroll_up();
        assert_eq!(log.scroll, 0);
    }

    #[test]
    fn push_appends_lines() {
        let mut log = LogState::new();
        log.push("[test] hello");
        assert_eq!(log.lines.last().unwrap(), "[test] hello");
    }
}
