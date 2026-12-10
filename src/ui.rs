//! Rendering: draw the pane tree, one block per leaf, plus a status bar.

use ratatui::layout::{Constraint, Direction, Layout as RatatuiLayout, Position, Rect};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
use ratatui::Frame;

use crate::app::App;
use crate::layout::PaneContent;

/// Draw the whole screen: panes on top, a one-line status bar at the bottom.
pub fn render(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    let chunks = RatatuiLayout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(1)])
        .split(area);
    app.main_area = chunks[0];

    let rects = app.layout.leaf_rects(chunks[0]);
    for (id, rect) in rects {
        render_pane(frame, app, id, rect);
    }
    let status = Paragraph::new(status_line(app)).style(Style::default().fg(Color::DarkGray));
    frame.render_widget(status, chunks[1]);
}

fn status_line(app: &App) -> String {
    if app.prefix_pending {
        return "Ctrl-W: v split | s split | x close | t type | h j k l focus | < > + - resize | q quit"
            .to_string();
    }
    let hints = "Ctrl-W v/s split · x close · t type · hjkl focus · <>+- resize · Ctrl-Q quit";
    if app.status.is_empty() {
        hints.to_string()
    } else {
        format!("{hints}   —   {}", app.status)
    }
}

fn render_pane(frame: &mut Frame, app: &mut App, id: u32, rect: Rect) {
    let Some(content) = app.layout.pane_content(id) else {
        return;
    };
    let focused = id == app.layout.focused;
    let title = match content {
        // The editor shows its filename (and `*` when dirty).
        PaneContent::Editor => match app.editors.get(&id) {
            Some(ed) => format!(" {} #{} ", ed.title(), id),
            None => format!(" {} #{} ", content.name(), id),
        },
        _ if content.is_implemented() => format!(" {} #{} ", content.name(), id),
        PaneContent::Sandbox if app.lab.is_some() => format!(" {} #{} (shard lab) ", content.name(), id),
        _ => format!(" {} #{} (stub) ", content.name(), id),
    };
    let border_style = if focused {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(title);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    match content {
        PaneContent::Shell => render_shell(frame, app, id, inner, focused),
        PaneContent::Log => render_log(frame, app, id, inner),
        PaneContent::Map => render_map(frame, app, inner),
        PaneContent::Sandbox if app.lab.is_some() => {
            let lab = app.lab.as_ref().unwrap();
            let rows = lab.view(inner.height as usize, inner.width as usize);
            frame.render_widget(Paragraph::new(rows.join("\n")), inner);
        }
        PaneContent::Sandbox => {
            let text = "SANDBOX — Faraday cage for captured AI shards.\n\nNot yet built: loading shards arrives in slice 02.4.\n\n`shard-lab` previews the shard engine here.";
            let para = Paragraph::new(text).wrap(Wrap { trim: true });
            frame.render_widget(para, inner);
        }
        PaneContent::Editor => render_editor(frame, app, id, inner, focused),
    }
}

fn render_shell(frame: &mut Frame, app: &App, id: u32, inner: Rect, focused: bool) {
    let Some(shell) = app.shells.get(&id) else {
        return;
    };
    if inner.height == 0 {
        return;
    }
    // Last (height - 1) rows of wrapped history, then the prompt line.
    // Every history line takes at least one row, so the last
    // `history_rows` lines are always enough to fill the pane.
    let history_rows = inner.height.saturating_sub(1) as usize;
    let rows = wrap_lines(shell.visible(history_rows), inner.width as usize);
    let skip = rows.len().saturating_sub(history_rows);
    let mut lines: Vec<Line> = rows.into_iter().skip(skip).map(Line::from).collect();
    lines.push(Line::from(vec![
        Span::styled(shell.prompt.clone(), Style::default().fg(Color::Green)),
        Span::raw(shell.input.clone()),
    ]));
    let para = Paragraph::new(lines);
    frame.render_widget(para, inner);
    if focused {
        let cursor_x = inner
            .x
            .saturating_add(shell.prompt.len() as u16)
            .saturating_add(shell.input.len() as u16);
        let cursor_y = inner.y.saturating_add(inner.height.saturating_sub(1));
        frame.set_cursor_position(Position::new(cursor_x, cursor_y));
    }
}

fn render_map(frame: &mut Frame, app: &App, inner: Rect) {
    let text = match &app.game.subnet {
        Some(subnet) => subnet.map_lines().join("\n"),
        None => {
            let mut lines = vec![
                "no subnet open — you are at the homelab.".to_string(),
                String::new(),
            ];
            if app.game.parked.is_some() {
                lines.push("a subnet is still open; 'dive' returns to it.".to_string());
            } else {
                lines.push("type 'dive' in a shell pane to open a subnet.".to_string());
            }
            lines.join("\n")
        }
    };
    // trim: false — the tree's indentation is leading whitespace, and
    // trimming it flattened the children of the last branch.
    let para = Paragraph::new(text).wrap(Wrap { trim: false });
    frame.render_widget(para, inner);
}

fn render_log(frame: &mut Frame, app: &App, id: u32, inner: Rect) {
    let Some(log) = app.logs.get(&id) else {
        return;
    };
    let height = inner.height as usize;
    let lines: Vec<Line> = wrap_lines(log.visible(height), inner.width as usize)
        .into_iter()
        .take(height)
        .map(Line::from)
        .collect();
    let para = Paragraph::new(lines);
    frame.render_widget(para, inner);
}

fn render_editor(frame: &mut Frame, app: &App, id: u32, inner: Rect, focused: bool) {
    let Some(ed) = app.editors.get(&id) else {
        return;
    };
    if inner.height == 0 {
        return;
    }
    // The last row is the message line (or the key hints when there is
    // no message); the buffer takes the rest.
    let body_rows = inner.height.saturating_sub(1) as usize;
    let mut lines: Vec<Line> = Vec::new();
    for (i, text) in ed
        .lines
        .iter()
        .enumerate()
        .skip(ed.scroll)
        .take(body_rows)
    {
        let num = format!("{:>3} ", i + 1);
        lines.push(Line::from(vec![
            Span::styled(num, Style::default().fg(Color::DarkGray)),
            Span::raw(text.as_str()),
        ]));
    }
    let footer = match &ed.message {
        Some(msg) => Line::from(Span::styled(
            msg.as_str(),
            Style::default().fg(Color::Green),
        )),
        None => Line::from(Span::styled(
            "type to edit · Ctrl-S save · Ctrl-E check · Ctrl-W t cycle",
            Style::default().fg(Color::DarkGray),
        )),
    };
    lines.push(footer);
    let para = Paragraph::new(lines);
    frame.render_widget(para, inner);
    if focused && ed.cursor_row >= ed.scroll {
        // Gutter is 4 columns wide ("NNN ").
        let cursor_x = inner
            .x
            .saturating_add(4)
            .saturating_add(ed.cursor_col as u16);
        let cursor_y = inner.y + (ed.cursor_row - ed.scroll) as u16;
        if cursor_y < inner.y + inner.height {
            frame.set_cursor_position(Position::new(cursor_x, cursor_y));
        }
    }
}

/// Word-wrap each line to `width` columns. Continuation rows are
/// indented two spaces so a wrapped line still reads as one line. A
/// word longer than a row is split mid-word.
pub fn wrap_lines(lines: &[String], width: usize) -> Vec<String> {
    let mut rows = Vec::new();
    for line in lines {
        wrap_line(line, width, &mut rows);
    }
    rows
}

fn wrap_line(line: &str, width: usize, rows: &mut Vec<String>) {
    const INDENT: &str = "  ";
    let cols = |s: &str| s.chars().count();
    if cols(line) <= width || width <= INDENT.len() {
        rows.push(line.to_string());
        return;
    }
    // A word "fits" if the row has room for it, not counting its
    // trailing space. Splitting inclusively keeps leading indentation.
    let fits = |row: &str, word: &str| cols(row) + cols(word.trim_end()) <= width;
    let mut row = String::new();
    for word in line.split_inclusive(' ') {
        let mut word = word;
        if !fits(&row, word) && !row.trim().is_empty() {
            rows.push(row.trim_end().to_string());
            row = INDENT.to_string();
            word = word.trim_start();
        }
        while !fits(&row, word) {
            let split = word
                .char_indices()
                .nth(width - cols(&row))
                .map_or(word.len(), |(i, _)| i);
            row.push_str(&word[..split]);
            rows.push(row);
            row = INDENT.to_string();
            word = &word[split..];
        }
        row.push_str(word);
    }
    if !row.trim().is_empty() {
        rows.push(row.trim_end().to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrap(line: &str, width: usize) -> Vec<String> {
        wrap_lines(&[line.to_string()], width)
    }

    #[test]
    fn short_lines_are_untouched() {
        assert_eq!(wrap("hello world", 20), ["hello world"]);
        assert_eq!(wrap("  indented", 20), ["  indented"]);
    }

    #[test]
    fn long_lines_wrap_at_word_boundaries_with_an_indent() {
        assert_eq!(
            wrap("the quick brown fox jumps over", 12),
            ["the quick", "  brown fox", "  jumps over"]
        );
    }

    #[test]
    fn no_row_is_wider_than_the_pane() {
        let line = "TUTORIAL 1/6 — Welcome to the homelab. Your starter routing key DF-LOW-7F3A is already decrypted — type `dive` to open your first subnet.";
        for width in [10, 17, 30, 40, 80] {
            let rows = wrap(line, width);
            assert!(rows.len() > 1);
            for r in &rows {
                assert!(r.chars().count() <= width, "{width}: {r:?}");
            }
            let joined: Vec<&str> = rows.iter().flat_map(|r| r.split_whitespace()).collect();
            let words: Vec<&str> = line.split_whitespace().collect();
            assert_eq!(joined.concat(), words.concat(), "no text lost at width {width}");
        }
    }

    #[test]
    fn words_longer_than_a_row_are_split() {
        let rows = wrap("abcdefghijklmnop", 6);
        assert!(rows.iter().all(|r| r.chars().count() <= 6), "{rows:?}");
        assert_eq!(rows.concat().replace(' ', ""), "abcdefghijklmnop");
    }
}
