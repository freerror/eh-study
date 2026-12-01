use ratatui::{
    Frame,
    layout::{Position, Rect},
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Block, BorderType, Borders, Padding, Paragraph},
};
use unicode_width::UnicodeWidthStr;

use crate::ui::{
    draft::Draft,
    text::{lines, wrap},
};

pub(super) const HEADING: Style = Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD);

pub(super) fn chrome<A>(
    frame: &mut Frame<'_>,
    header: &str,
    help: &str,
    status: Option<&str>,
    draft: Option<&Draft<A>>,
) -> Rect {
    let mut area = framed_area(frame, help);
    if area.is_empty() {
        return area;
    }
    let header = lines(header, area.width)
        .into_iter()
        .map(|line| line.style(HEADING));
    draw_top(
        frame,
        &mut area,
        header,
        if draft.is_some() { 1 } else { 2 },
    );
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
    let footer = controls(help, area.width);
    let height = area.height.saturating_sub(1).min(footer.len() as u16);
    area.height -= height;
    frame.render_widget(
        Paragraph::new(footer),
        Rect::new(area.x, area.bottom(), area.width, height),
    );
    area
}

fn framed_area(frame: &mut Frame<'_>, help: &str) -> Rect {
    let area = frame.area();
    if area.width < 20 || area.height < 10 {
        return area;
    }
    // Budget for borders, the wrapped shortcuts, two header rows and three body rows.
    let required = 2 + controls(help, area.width - 4).len() + 2 + 3;
    let spare = usize::from(area.height).checked_sub(required);
    let Some(spare) = spare else { return area };
    let vertical = u16::from(area.height >= 16 && spare >= 2);
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .padding(Padding::new(1, 1, vertical, vertical));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    inner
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
    let mut current = String::new();
    for shortcut in help.split(" | ") {
        if !current.is_empty() && current.width() + 3 + shortcut.width() > width {
            rows.push(Line::raw(std::mem::take(&mut current)));
        }
        if shortcut.width() > width {
            rows.extend(wrap(shortcut, width).into_iter().map(Line::raw));
        } else {
            if !current.is_empty() {
                current.push_str(" | ");
            }
            current.push_str(shortcut);
        }
    }
    if !current.is_empty() {
        rows.push(Line::raw(current));
    }
    rows
}
