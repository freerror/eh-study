mod review;

use ratatui::{
    Frame,
    layout::{Position, Rect},
    style::{Color, Modifier, Style},
    text::Line,
    widgets::Paragraph,
};
use unicode_width::UnicodeWidthStr;

use eh_study::Phase;

use super::{
    draft::Draft,
    outline::{Item, Location, Viewport, items},
    study::StudyScreen,
    text::{input_lines, lines, markdown_heading, wrap},
};

const EDIT_HELP: &str = "Enter: commit | Esc: cancel | ←/→: cursor";
const NAV: &str = "↑/↓: select | PgUp/PgDn: scroll | q: quit";

pub(super) struct PickerView<'a> {
    pub names: &'a [String],
    pub viewport: &'a mut Viewport,
    pub draft: Option<&'a Draft<()>>,
    pub status: Option<&'a str>,
}

pub(super) fn picker(frame: &mut Frame<'_>, picker: PickerView<'_>) {
    let (help, header) = if picker.draft.is_some() {
        (EDIT_HELP.to_owned(), "New target title")
    } else {
        (
            format!("n: new | Enter: open | r: refresh | {NAV}"),
            "eh-study · Targets",
        )
    };
    let area = chrome(frame, header, &help, picker.status, picker.draft);
    let rows = picker.names.iter().map(|name| lines(name, area.width));
    if picker.names.is_empty() {
        frame.render_widget(
            Paragraph::new(lines(
                "No targets listed. Press n to create one.",
                area.width,
            )),
            area,
        );
    } else {
        draw_rows(frame, area, picker.viewport, rows.map(Row::from));
    }
}

pub(super) fn study(frame: &mut Frame<'_>, study: &mut StudyScreen, status: Option<&str>) {
    let phase = study.target.phase();
    let actions = match phase {
        Phase::Survey => "a: add question | r: begin reading",
        Phase::Reading => "s: start reciting | a: add bullet | n: add child | e: edit bullet",
        Phase::Reciting => return recall_view(frame, study, status),
        Phase::Reviewing => return review::render(frame, study, status),
    };
    let (header, help) = if let Some(draft) = &study.draft {
        (draft.action.label().to_owned(), EDIT_HELP.to_owned())
    } else {
        let title = markdown_heading(study.target.title()).0;
        (
            format!("{phase:?}: {title}"),
            format!("{actions} | Esc: targets | {NAV}"),
        )
    };
    let area = chrome(frame, &header, &help, status, study.draft.as_ref());
    let items = items(&study.target);
    if items.is_empty() {
        frame.render_widget(
            Paragraph::new(lines(
                "Survey your target and add a question (a).",
                area.width,
            )),
            area,
        );
    } else {
        let rows = items.iter().map(|item| item_lines(item, area.width));
        draw_rows(frame, area, &mut study.view, rows.map(Row::from));
    }
}

fn recall_view(frame: &mut Frame<'_>, study: &mut StudyScreen, status: Option<&str>) {
    let help = if study.recall.is_some() {
        "Esc: done editing | Enter: new line | ←/→: cursor | ↑/↓: line | Ctrl+C: quit"
    } else {
        "f: finish reciting | Enter: edit recall | Esc: targets | ↑/↓: question | PgUp/PgDn: scroll | q: quit"
    };
    let title = markdown_heading(study.target.title()).0;
    let header = format!(
        "Reciting: {title} · Session {}",
        study.target.sessions().len()
    );
    let area = chrome::<()>(frame, &header, help, status, None);
    let rows = study
        .target
        .questions()
        .iter()
        .enumerate()
        .map(|(index, question)| {
            // Deliberately render only the prompt and this session's recall, never
            // the entry outline or any earlier session's answers.
            let item = Item {
                location: Location {
                    question: question.id,
                    path: vec![],
                },
                number: index + 1,
                text: &question.prompt,
            };
            let answer = study
                .target
                .sessions()
                .last()
                .and_then(|s| s.answer(question.id));
            let editor = study
                .recall
                .as_ref()
                .filter(|editor| editor.action == question.id);
            let text = editor
                .map(|editor| editor.text.as_str())
                .or_else(|| answer.map(|answer| answer.recall.as_str()))
                .unwrap_or_default();
            recall_row(&item, text, area.width, editor.map(Draft::cursor))
        });
    draw_rows(frame, area, &mut study.view, rows);
}

fn recall_row(item: &Item<'_>, recall: &str, width: u16, cursor: Option<usize>) -> Row {
    let mut lines = item_lines(item, width);
    lines.push(Line::raw("Recall:"));
    let (answer, caret) = input_lines(recall, cursor, width);
    let cursor = caret.map(|(row, col)| (lines.len() + row, col));
    lines.extend(answer);
    lines.push(Line::raw(""));
    Row { lines, cursor }
}

fn chrome<A>(
    frame: &mut Frame<'_>,
    header: &str,
    help: &str,
    status: Option<&str>,
    draft: Option<&Draft<A>>,
) -> Rect {
    let mut area = frame.area();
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

fn draw_top<'a>(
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

const HEADING: Style = Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD);

struct Row {
    lines: Vec<Line<'static>>,
    cursor: Option<(usize, u16)>,
}

impl From<Vec<Line<'static>>> for Row {
    fn from(lines: Vec<Line<'static>>) -> Self {
        Self {
            lines,
            cursor: None,
        }
    }
}

fn draw_rows(
    frame: &mut Frame<'_>,
    area: Rect,
    view: &mut Viewport,
    rows: impl Iterator<Item = Row>,
) {
    let mut starts = vec![0];
    let mut lines = Vec::new();
    let mut cursor = None;
    for row in rows {
        if let Some((offset, column)) = row.cursor {
            cursor = Some((lines.len() + offset, column));
        }
        lines.extend(row.lines);
        starts.push(lines.len());
    }
    let visible = view.visible(&starts, area.height as usize, cursor.map(|(row, _)| row));
    if visible.is_empty() {
        return;
    }
    let selected = starts[view.selected]..starts[view.selected + 1];
    let rows: Vec<_> = lines
        .into_iter()
        .skip(visible.start)
        .take(visible.len())
        .enumerate()
        .map(|(offset, mut line)| {
            if selected.contains(&(visible.start + offset)) {
                line.style = line.style.add_modifier(Modifier::REVERSED);
            }
            line
        })
        .collect();
    draw_window(frame, area, rows, cursor, visible);
}

fn draw_single(frame: &mut Frame<'_>, area: Rect, view: &mut Viewport, row: Row) {
    let visible = view.visible(
        &[0, row.lines.len()],
        area.height.into(),
        row.cursor.map(|c| c.0),
    );
    let rows = row
        .lines
        .into_iter()
        .skip(visible.start)
        .take(visible.len())
        .collect();
    draw_window(frame, area, rows, row.cursor, visible);
}

fn draw_window(
    frame: &mut Frame<'_>,
    area: Rect,
    rows: Vec<Line<'static>>,
    cursor: Option<(usize, u16)>,
    visible: std::ops::Range<usize>,
) {
    frame.render_widget(Paragraph::new(rows), area);
    if let Some((row, col)) = cursor
        && visible.contains(&row)
        && col < area.width
    {
        frame.set_cursor_position(Position::new(
            area.x + col,
            area.y + (row - visible.start) as u16,
        ));
    }
}

fn item_lines(item: &Item<'_>, width: u16) -> Vec<Line<'static>> {
    let width = usize::from(width);
    let prefix = item_prefix(item, width);
    let indent = " ".repeat(prefix.width());
    let mut first = true;
    let mut out = Vec::new();
    for logical in item.text.split('\n') {
        let (text, level) = markdown_heading(logical);
        let style = match (item.number, level) {
            (1.., _) | (_, 1..=2) => HEADING,
            (_, 3..) => Style::new().add_modifier(Modifier::BOLD),
            _ => Style::new(),
        };
        for text in wrap(text, width.saturating_sub(prefix.width())) {
            let leading = if first { &prefix } else { &indent };
            out.push(Line::raw(format!("{leading}{text}")).style(style));
            first = false;
        }
    }
    out
}

fn item_prefix(item: &Item<'_>, width: usize) -> String {
    let depth = item.location.path.len();
    let max_indent = (width / 4).min(12);
    let prefix = if depth == 0 {
        format!("Q{} ", item.number)
    } else if depth.saturating_mul(2) <= max_indent || depth == 1 {
        format!("{}- ", " ".repeat((depth * 2).min(max_indent)))
    } else {
        // Keep depth visible once indentation would crowd out text.
        format!("{}-{depth} ", " ".repeat(max_indent))
    };
    if prefix.len() < width {
        prefix
    } else if width > 1 {
        if depth == 0 { "Q".into() } else { "-".into() }
    } else {
        String::new()
    }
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
