mod chrome;
mod entry;
mod review;

use ratatui::{
    Frame,
    layout::{Position, Rect},
    style::{Modifier, Style},
    text::Line,
    widgets::Paragraph,
};
use unicode_width::UnicodeWidthStr;

use eh_study::Phase;

use self::chrome::{HEADING, chrome};

use super::{
    draft::Draft,
    outline::{Item, Location, Viewport},
    study::{Edit, MODES, StudyScreen},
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
    if study.choosing_mode {
        return modes(frame, study, status);
    }
    let phase = study.target.phase();
    let actions = match phase {
        Phase::Survey => "a: add question | e: edit question | r: begin reading",
        Phase::Reading => "s: start reciting | a: add bullet | n: add child | e: edit bullet",
        Phase::Reciting => return recall_view(frame, study, status),
        Phase::Reviewing => return review::render(frame, study, status),
    };
    let title = markdown_heading(study.target.title()).0;
    let help = if study.draft.is_some() {
        EDIT_HELP.to_owned()
    } else {
        format!("{actions} | Esc: targets | ↑/↓: select | PgUp/PgDn: scroll | Tab: modes | q: quit")
    };
    let area = chrome::<()>(frame, &format!("{phase:?}: {title}"), &help, status, None);
    entry::render(frame, area, study);
}

fn modes(frame: &mut Frame<'_>, study: &StudyScreen, status: Option<&str>) {
    let help = "1–4: switch | Esc/Tab: cancel";
    let area = chrome::<()>(frame, "Study modes", help, status, None);
    let rows: Vec<_> = MODES
        .iter()
        .enumerate()
        .flat_map(|(index, mode)| {
            let current = if *mode == study.target.phase() {
                " (current)"
            } else {
                ""
            };
            lines(&format!("{}: {mode:?}{current}", index + 1), area.width)
        })
        .collect();
    frame.render_widget(Paragraph::new(rows), area);
}

fn recall_view(frame: &mut Frame<'_>, study: &mut StudyScreen, status: Option<&str>) {
    let help = if study.recall.is_some() {
        "Esc: done editing | Enter: new line | ←/→: cursor | ↑/↓: line | Ctrl+C: quit"
    } else {
        "f: finish reciting | Enter: edit recall | Esc: targets | ↑/↓: question | PgUp/PgDn: scroll | Tab: modes | q: quit"
    };
    let title = markdown_heading(study.target.title()).0;
    let header = format!(
        "Reciting: {title} · Session {}",
        study.target.sessions().len()
    );
    let area = chrome::<()>(frame, &header, help, status, None);
    let rows = study
        .target
        .session_questions()
        .into_iter()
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
    let prefix = item_prefix(item.number, item.location.path.len(), width);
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

fn item_prefix(number: usize, depth: usize, width: usize) -> String {
    let max_indent = (width / 4).min(12);
    let prefix = if depth == 0 {
        format!("Q{number} ")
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
