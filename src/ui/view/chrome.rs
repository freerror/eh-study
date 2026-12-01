use ratatui::{
    Frame,
    layout::{Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Padding, Paragraph},
};
use unicode_width::UnicodeWidthStr;

use crate::ui::{
    draft::Draft,
    text::{lines, wrap},
};

pub(super) const HEADING: Style = Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD);
pub(super) const MUTED: Style = Style::new().add_modifier(Modifier::DIM);
const KEY: Style = Style::new().add_modifier(Modifier::BOLD);
const WIDE_LEFT: u16 = 4;
const WIDE_RIGHT: u16 = 2;

pub(super) struct Header<'a> {
    pub title: &'a str,
    pub detail: Option<Line<'static>>,
    /// Optional chrome leaves this many rows for the main content when it fits.
    pub body_rows: u16,
}

pub(super) fn chrome<A>(
    frame: &mut Frame<'_>,
    header: Header<'_>,
    help: &str,
    status: Option<&str>,
    draft: Option<&Draft<A>>,
) -> Rect {
    let mut area = framed_area(frame, help);
    if area.is_empty() {
        return area;
    }
    let footer = controls(help, area.width);
    let footer_height = footer.len() as u16;
    let title = lines(header.title, area.width)
        .into_iter()
        .map(|line| line.style(HEADING));
    draw_top(frame, &mut area, title, if draft.is_some() { 1 } else { 2 });
    if let Some(detail) = header.detail
        && detail.width() <= usize::from(area.width)
        && area.height.saturating_sub(footer_height) >= header.body_rows + 2
    {
        draw_top(frame, &mut area, [detail], 1);
    }
    if let Some(draft) = draft
        && area.height > 0
    {
        let (text, cursor) = draft.window(area.width);
        draw_top(
            frame,
            &mut area,
            [Line::raw(text).style(Modifier::REVERSED)],
            1,
        );
        frame.set_cursor_position(Position::new(area.x + cursor, area.y - 1));
    }
    if let Some(status) = status {
        let status = lines(status, area.width)
            .into_iter()
            .map(|line| line.style(Color::Yellow));
        draw_top(frame, &mut area, status, 3);
    }
    let has_room_for_rule = area.height.saturating_sub(footer_height) > header.body_rows;
    draw_footer(frame, area, footer, has_room_for_rule)
}

fn draw_footer(
    frame: &mut Frame<'_>,
    mut area: Rect,
    footer: Vec<Line<'static>>,
    show_rule: bool,
) -> Rect {
    let height = area.height.saturating_sub(1).min(footer.len() as u16);
    area.height -= height;
    frame.render_widget(
        Paragraph::new(footer),
        Rect::new(area.x, area.bottom(), area.width, height),
    );
    if area.width >= 40 && show_rule {
        area.height -= 1;
        let rule = Line::styled("─".repeat(area.width.into()), MUTED);
        frame.render_widget(
            Paragraph::new(rule),
            Rect::new(area.x, area.bottom(), area.width, 1),
        );
    }
    area
}

fn framed_area(frame: &mut Frame<'_>, help: &str) -> Rect {
    let area = frame.area();
    if area.width < 20 || area.height < 10 {
        return area;
    }
    let Some(padding) = frame_padding(area, help) else {
        return area;
    };
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(MUTED)
        .padding(padding);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    inner
}

fn frame_padding(area: Rect, help: &str) -> Option<Padding> {
    // Reserve borders, two title rows and three body rows after wrapping the shortcuts.
    let spare = |left, right| {
        let width = area.width - 2 - left - right;
        usize::from(area.height).checked_sub(7 + controls(help, width).len())
    };
    let (left, right, spare) = match (area.width >= 48)
        .then(|| spare(WIDE_LEFT, WIDE_RIGHT))
        .flatten()
    {
        Some(spare) => (WIDE_LEFT, WIDE_RIGHT, spare),
        None => (1, 1, spare(1, 1)?),
    };
    let vertical = u16::from(area.height >= 16 && spare >= 2);
    Some(Padding::new(left, right, vertical, vertical))
}

pub(super) fn draw_top<'a>(
    frame: &mut Frame<'_>,
    area: &mut Rect,
    rows: impl IntoIterator<Item = Line<'a>>,
    max: u16,
) {
    let rows: Vec<_> = rows
        .into_iter()
        .take(max.min(area.height) as usize)
        .collect();
    let height = rows.len() as u16;
    frame.render_widget(
        Paragraph::new(rows),
        Rect::new(area.x, area.y, area.width, height),
    );
    area.y += height;
    area.height -= height;
}

/// Keep a shortcut with its label when it fits on one terminal row.
fn controls(help: &str, width: u16) -> Vec<Line<'static>> {
    let width = usize::from(width);
    let mut rows = Vec::new();
    let mut current = Line::default();
    for shortcut in help.split(" | ") {
        if !current.spans.is_empty() && current.width() + 3 + shortcut.width() > width {
            rows.push(std::mem::take(&mut current));
        }
        if shortcut.width() > width {
            rows.extend(wrap(shortcut, width).into_iter().map(Line::raw));
        } else {
            if !current.spans.is_empty() {
                current.spans.push(Span::styled(" | ", MUTED));
            }
            let (key, label) = shortcut.split_once(':').unwrap_or((shortcut, ""));
            current.spans.push(Span::styled(key.to_owned(), KEY));
            if !label.is_empty() {
                current.spans.push(Span::raw(format!(":{label}")));
            }
        }
    }
    if !current.spans.is_empty() {
        rows.push(current);
    }
    rows
}
