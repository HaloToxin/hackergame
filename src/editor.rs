//! In-game code editor (slice 01.6, issues #104, #105, #106).
//!
//! One editor pane holds one script buffer: lines of text, a cursor,
//! and an optional filename (the saved script's name, e.g.
//! `recon.pipe`). Typing inserts, Enter splits a line, Backspace
//! deletes, arrows move the cursor. Ctrl-S saves to the homelab's
//! scripts directory (see `crate::scripts`); the editor also
//! compiles its buffer on demand, so errors show up before a script
//! ever runs.

use std::path::{Path, PathBuf};

/// State for one editor pane.
#[derive(Debug, Clone)]
pub struct EditorState {
    /// Buffer lines (no trailing newline stored per line).
    pub lines: Vec<String>,
    /// Cursor row (0-based, into `lines`).
    pub cursor_row: usize,
    /// Cursor column (0-based, in *characters* within the line).
    pub cursor_col: usize,
    /// Saved script name (`recon.pipe`), if this buffer has one.
    pub filename: Option<String>,
    /// True since the last save (or load).
    pub dirty: bool,
    /// One-line feedback shown at the bottom of the pane ("saved …",
    /// "compiles clean", a compile error).
    pub message: Option<String>,
    /// First visible row (the pane scrolls to keep the cursor in view).
    pub scroll: usize,
}

impl Default for EditorState {
    fn default() -> Self {
        Self::new()
    }
}

impl EditorState {
    pub fn new() -> Self {
        EditorState {
            lines: vec![String::new()],
            cursor_row: 0,
            cursor_col: 0,
            filename: None,
            dirty: false,
            message: None,
            scroll: 0,
        }
    }

    /// Load `text` into the buffer under `filename`. A trailing
    /// newline in the file does not create an extra empty line.
    pub fn load(filename: &str, text: &str) -> Self {
        let mut lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();
        if lines.is_empty() {
            lines.push(String::new());
        }
        EditorState {
            lines,
            cursor_row: 0,
            cursor_col: 0,
            filename: Some(filename.to_string()),
            dirty: false,
            message: Some(format!("opened {filename}")),
            scroll: 0,
        }
    }

    /// The buffer as file text: lines joined by newlines, with a
    /// trailing newline when there is any content.
    pub fn text(&self) -> String {
        let joined = self.lines.join("\n");
        if joined.is_empty() {
            joined
        } else {
            format!("{joined}\n")
        }
    }

    /// Title for the pane border: filename or "untitled", plus `*`
    /// when the buffer has unsaved changes.
    pub fn title(&self) -> String {
        let name = self
            .filename
            .clone()
            .unwrap_or_else(|| "untitled".to_string());
        if self.dirty {
            format!("{name} *")
        } else {
            name
        }
    }

    // --- Editing ---

    fn line_chars(&self) -> Vec<char> {
        self.lines[self.cursor_row].chars().collect()
    }

    fn set_line(&mut self, chars: Vec<char>) {
        self.lines[self.cursor_row] = chars.into_iter().collect();
    }

    pub fn insert_char(&mut self, c: char) {
        let mut chars = self.line_chars();
        chars.insert(self.cursor_col, c);
        self.set_line(chars);
        self.cursor_col += 1;
        self.dirty = true;
    }

    /// Tab inserts two spaces (scripts are small; no tab stops).
    pub fn insert_tab(&mut self) {
        self.insert_char(' ');
        self.insert_char(' ');
    }

    /// Split the line at the cursor; the cursor lands at the start of
    /// the new line.
    pub fn newline(&mut self) {
        let chars = self.line_chars();
        let (before, after): (Vec<char>, Vec<char>) =
            (chars[..self.cursor_col].to_vec(), chars[self.cursor_col..].to_vec());
        self.lines[self.cursor_row] = before.into_iter().collect();
        self.lines
            .insert(self.cursor_row + 1, after.into_iter().collect());
        self.cursor_row += 1;
        self.cursor_col = 0;
        self.dirty = true;
    }

    /// Delete the character before the cursor; at a line start, join
    /// with the previous line.
    pub fn backspace(&mut self) {
        if self.cursor_col > 0 {
            let mut chars = self.line_chars();
            chars.remove(self.cursor_col - 1);
            self.set_line(chars);
            self.cursor_col -= 1;
            self.dirty = true;
        } else if self.cursor_row > 0 {
            let line = self.lines.remove(self.cursor_row);
            self.cursor_row -= 1;
            let prev_len = self.lines[self.cursor_row].chars().count();
            self.lines[self.cursor_row].push_str(&line);
            self.cursor_col = prev_len;
            self.dirty = true;
        }
    }

    /// Delete the character at the cursor; at a line end, join with
    /// the next line.
    pub fn delete_char(&mut self) {
        let mut chars = self.line_chars();
        if self.cursor_col < chars.len() {
            chars.remove(self.cursor_col);
            self.set_line(chars);
            self.dirty = true;
        } else if self.cursor_row + 1 < self.lines.len() {
            let next = self.lines.remove(self.cursor_row + 1);
            self.lines[self.cursor_row].push_str(&next);
            self.dirty = true;
        }
    }

    // --- Cursor movement (clamped to the buffer) ---

    pub fn move_left(&mut self) {
        if self.cursor_col > 0 {
            self.cursor_col -= 1;
        } else if self.cursor_row > 0 {
            self.cursor_row -= 1;
            self.cursor_col = self.lines[self.cursor_row].chars().count();
        }
    }

    pub fn move_right(&mut self) {
        let len = self.lines[self.cursor_row].chars().count();
        if self.cursor_col < len {
            self.cursor_col += 1;
        } else if self.cursor_row + 1 < self.lines.len() {
            self.cursor_row += 1;
            self.cursor_col = 0;
        }
    }

    pub fn move_up(&mut self) {
        if self.cursor_row > 0 {
            self.cursor_row -= 1;
            self.clamp_col();
        }
    }

    pub fn move_down(&mut self) {
        if self.cursor_row + 1 < self.lines.len() {
            self.cursor_row += 1;
            self.clamp_col();
        }
    }

    pub fn move_home(&mut self) {
        self.cursor_col = 0;
    }

    pub fn move_end(&mut self) {
        self.cursor_col = self.lines[self.cursor_row].chars().count();
    }

    fn clamp_col(&mut self) {
        let len = self.lines[self.cursor_row].chars().count();
        if self.cursor_col > len {
            self.cursor_col = len;
        }
    }

    /// Keep the cursor on screen: `height` is the pane's inner height
    /// in rows (the message line, if any, takes one of them).
    pub fn ensure_cursor_visible(&mut self, height: usize) {
        if height == 0 {
            return;
        }
        if self.cursor_row < self.scroll {
            self.scroll = self.cursor_row;
        } else if self.cursor_row >= self.scroll + height {
            self.scroll = self.cursor_row + 1 - height;
        }
    }

    // --- Save / compile ---

    /// Save the buffer to the homelab's scripts directory. Needs a
    /// filename — an untitled buffer says so instead of guessing one.
    pub fn save(&mut self, dir: &Path) -> Result<PathBuf, String> {
        let Some(name) = self.filename.clone() else {
            return Err("no filename — use 'edit <name>' to name this script".to_string());
        };
        let path = crate::scripts::save_script(dir, &name, &self.text())
            .map_err(|e| format!("could not save {name}: {e}"))?;
        self.dirty = false;
        self.message = Some(format!("saved {name}"));
        Ok(path)
    }

    /// Compile the buffer without running it (issue #106): errors are
    /// the same readable Pipe errors the shell shows, so a script can
    /// be fixed before it ever runs. Compiling never touches the dive
    /// or the network (issue #22).
    pub fn compile_check(&mut self) -> Result<usize, String> {
        match crate::pipe::compile_source(&self.text()) {
            Ok(program) => {
                let n = program.instrs.len();
                self.message = Some(format!("compiles clean — {n} instructions"));
                Ok(n)
            }
            Err(e) => {
                self.message = Some(e.to_string());
                Err(e.to_string())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        std::env::temp_dir().join(format!(
            "hackergame-editor-test-{}-{}",
            std::process::id(),
            n
        ))
    }

    fn type_text(ed: &mut EditorState, text: &str) {
        for c in text.chars() {
            if c == '\n' {
                ed.newline();
            } else {
                ed.insert_char(c);
            }
        }
    }

    #[test]
    fn typing_inserts_and_newline_splits() {
        let mut ed = EditorState::new();
        type_text(&mut ed, "servers | count");
        assert_eq!(ed.lines, vec!["servers | count".to_string()]);
        assert_eq!(ed.text(), "servers | count\n");
        assert!(ed.dirty);
        ed.newline();
        type_text(&mut ed, "vaults");
        assert_eq!(ed.lines, vec!["servers | count".to_string(), "vaults".to_string()]);
        assert_eq!(ed.text(), "servers | count\nvaults\n");
    }

    #[test]
    fn backspace_deletes_and_joins_lines() {
        let mut ed = EditorState::new();
        type_text(&mut ed, "abc");
        ed.backspace();
        assert_eq!(ed.lines[0], "ab");
        type_text(&mut ed, "\ndef");
        assert_eq!(ed.lines, vec!["ab".to_string(), "def".to_string()]);
        // Backspace at a line start joins the lines.
        ed.cursor_col = 0;
        ed.backspace();
        assert_eq!(ed.lines, vec!["abdef".to_string()]);
        assert_eq!(ed.cursor_col, 2);
    }

    #[test]
    fn cursor_moves_and_clamps_to_line_length() {
        let mut ed = EditorState::new();
        type_text(&mut ed, "long line\nshort");
        ed.move_up();
        assert_eq!(ed.cursor_row, 0);
        assert_eq!(ed.cursor_col, 5); // clamped to "short"'s length
        ed.move_end();
        assert_eq!(ed.cursor_col, 9);
        ed.move_down();
        assert_eq!(ed.cursor_row, 1);
        assert_eq!(ed.cursor_col, 5);
        ed.move_left();
        ed.move_left();
        assert_eq!(ed.cursor_col, 3);
        ed.move_home();
        assert_eq!(ed.cursor_col, 0);
    }

    #[test]
    fn tab_inserts_two_spaces() {
        let mut ed = EditorState::new();
        ed.insert_tab();
        assert_eq!(ed.lines[0], "  ");
        assert_eq!(ed.cursor_col, 2);
    }

    #[test]
    fn load_and_save_round_trip() {
        let dir = temp_dir();
        let mut ed = EditorState::load("recon.pipe", "servers | grep db\nvaults | count\n");
        assert_eq!(ed.filename.as_deref(), Some("recon.pipe"));
        assert!(!ed.dirty);
        let path = ed.save(&dir).expect("save");
        assert!(path.ends_with("recon.pipe"));
        assert!(!ed.dirty);
        let loaded = EditorState::load("recon.pipe", &fs::read_to_string(&path).unwrap());
        assert_eq!(loaded.lines, ed.lines);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_without_a_filename_says_so() {
        let dir = temp_dir();
        let mut ed = EditorState::new();
        type_text(&mut ed, "servers");
        assert!(ed.save(&dir).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn compile_check_reports_clean_and_errors() {
        let mut ed = EditorState::new();
        type_text(&mut ed, "servers | count");
        assert!(ed.compile_check().is_ok());
        assert!(ed.message.as_ref().unwrap().contains("compiles clean"));
        let mut ed = EditorState::new();
        type_text(&mut ed, "servrs | count");
        assert!(ed.compile_check().is_err());
        assert!(ed
            .message
            .as_ref()
            .unwrap()
            .contains("did you mean 'servers'?"));
    }

    #[test]
    fn ensure_cursor_visible_scrolls_to_follow() {
        let mut ed = EditorState::new();
        for _ in 0..10 {
            ed.newline();
        }
        ed.ensure_cursor_visible(5);
        assert_eq!(ed.scroll, 6); // rows 6..11 visible, cursor on row 10
        ed.cursor_row = 0;
        ed.ensure_cursor_visible(5);
        assert_eq!(ed.scroll, 0);
    }
}
