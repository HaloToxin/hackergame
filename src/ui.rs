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
    let title = if content.is_implemented() {
        format!(" {} #{} ", content.name(), id)
    } else {
        format!(" {} #{} (stub) ", content.name(), id)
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
        PaneContent::Sandbox => {
            let text = "SANDBOX — Faraday cage for captured AI shards.\n\nNot yet built. The shard engine arrives with\nmilestone 02 (Home and the cagebox).";
            let para = Paragraph::new(text).wrap(Wrap { trim: true });
            frame.render_widget(para, inner);
        }
        PaneContent::Editor => {
            let text = "EDITOR — in-game code editor.\n\nNot yet built. Script writing arrives with\nslice 01.6 (Write and run scripts).";
            let para = Paragraph::new(text).wrap(Wrap { trim: true });
            frame.render_widget(para, inner);
        }
    }
}

fn render_shell(frame: &mut Frame, app: &App, id: u32, inner: Rect, focused: bool) {
    let Some(shell) = app.shells.get(&id) else {
        return;
    };
    if inner.height == 0 {
        return;
    }
    // Last (height - 1) history lines, then the prompt line.
    let history_rows = inner.height.saturating_sub(1) as usize;
    let mut lines: Vec<Line> = shell
        .visible(history_rows)
        .iter()
        .map(|l| Line::from(l.as_str()))
        .collect();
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
    let para = Paragraph::new(text).wrap(Wrap { trim: true });
    frame.render_widget(para, inner);
}

fn render_log(frame: &mut Frame, app: &App, id: u32, inner: Rect) {
    let Some(log) = app.logs.get(&id) else {
        return;
    };
    let lines: Vec<Line> = log
        .visible(inner.height as usize)
        .iter()
        .map(|l| Line::from(l.as_str()))
        .collect();
    let para = Paragraph::new(lines);
    frame.render_widget(para, inner);
}
