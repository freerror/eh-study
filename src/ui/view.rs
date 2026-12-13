mod chrome;
mod entry;
mod review;

use ratatui::{
    Frame,
    layout::{Position, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};
use unicode_width::UnicodeWidthStr;

use eh_study::{Phase, StudyTarget};

use self::chrome::{HEADING, Header, MUTED, chrome};

use super::{
    draft::Draft,
    outline::{Item, Viewport},
    study::{Edit, MODES, SourceScreen, StudyScreen},
    text::{input_lines, lines, markdown_heading, wrap},
};

const EDIT_HELP: &str = "Enter: commit | Esc/Ctrl+S: save | Ctrl+G: cancel | ←/→: cursor";
const NAV: &str = "↑/↓ j/k: select | PgUp/PgDn: scroll";
const MODE_HELP: &str = "i: source | ←/→: modes";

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
            format!("n: new | Enter: open | r: refresh | {NAV} | q: quit"),
            "eh-study · Targets",
        )
    };
    let count = picker.names.len();
    let detail = picker.draft.is_none().then(|| {
        let noun = if count == 1 { "target" } else { "targets" };
        Line::styled(format!("Study library  ·  {count} {noun}"), MUTED)
    });
    let area = chrome(
        frame,
        Header {
            title: header,
            detail,
            body_rows: 6,
        },
        &help,
        picker.status,
        picker.draft,
    );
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
    if let Some(source) = &mut study.source {
        return source_notes(frame, &study.target, source, status);
    }
    if study.choosing_mode {
        return modes(frame, study, status);
    }
    let phase = study.target.phase();
    let actions = match phase {
        Phase::Survey => "a: add question | e: edit question | d: delete | r: begin reading",
        Phase::Reading => {
            "s: start reciting | a: add bullet | n: child | d: delete | e: edit bullet"
        }
        Phase::Reciting => {
            "f: finish reciting | a: add bullet | n: child | p: insight | d: delete | e: edit bullet"
        }
        Phase::Reviewing => return review::render(frame, study, status),
    };
    let title = markdown_heading(study.target.title()).0;
    let help = if study.draft.is_some() {
        EDIT_HELP.to_owned()
    } else {
        format!("{actions} | {MODE_HELP} | Esc: targets | q: quit | {NAV}")
    };
    let mut header = format!("{phase:?}: {title}");
    if phase == Phase::Reciting {
        header.push_str(&format!(" · Session {}", study.target.sessions().len()));
    }
    let area = chrome::<()>(frame, study_header(&header, phase), &help, status, None);
    entry::render(frame, area, study);
}

fn source_notes(
    frame: &mut Frame<'_>,
    target: &StudyTarget,
    source: &mut SourceScreen,
    status: Option<&str>,
) {
    let caret = source.editor.as_ref().map(Draft::cursor);
    let help = if caret.is_some() {
        "Esc/Ctrl+S: done | Enter: new line | Arrows: cursor | Autosaves as you type"
    } else {
        "Esc: back | e: edit source | PgUp/PgDn: scroll"
    };
    let title = format!("Source notes (optional): {}", target.title());
    let area = chrome::<()>(
        frame,
        Header {
            title: &title,
            detail: Some(Line::styled("Author, link, pages or other Markdown", MUTED)),
            body_rows: 3,
        },
        help,
        status,
        None,
    );
    let text = if caret.is_none() && target.source().is_empty() {
        "No source notes yet."
    } else {
        target.source()
    };
    let (lines, cursor) = input_lines(text, caret, area.width);
    draw_single(frame, area, &mut source.view, Row { lines, cursor });
}

fn study_header(title: &str, phase: Phase) -> Header<'_> {
    let mut spans = Vec::new();
    for (index, (mode, label)) in MODES
        .into_iter()
        .zip(["Survey", "Read", "Recite", "Review"])
        .enumerate()
    {
        if index > 0 {
            spans.push(Span::styled("  ›  ", MUTED));
        }
        spans.push(if mode == phase {
            Span::styled(format!("[{label}]"), HEADING)
        } else {
            Span::styled(label, MUTED)
        });
    }
    Header {
        title,
        detail: Some(Line::from(spans)),
        body_rows: if phase == Phase::Reviewing { 11 } else { 6 },
    }
}

fn modes(frame: &mut Frame<'_>, study: &StudyScreen, status: Option<&str>) {
    let help = "1–4: switch | Esc/Tab: cancel";
    let area = chrome::<()>(
        frame,
        study_header("Study modes", study.target.phase()),
        help,
        status,
        None,
    );
    let rows: Vec<_> = MODES
        .iter()
        .enumerate()
        .flat_map(|(index, mode)| {
            let active = *mode == study.target.phase();
            let current = if active { " (current)" } else { "" };
            lines(&format!("{}: {mode:?}{current}", index + 1), area.width)
                .into_iter()
                .map(move |line| if active { line.style(HEADING) } else { line })
        })
        .collect();
    frame.render_widget(Paragraph::new(rows), area);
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
    if area.x >= 5 && selected.end > visible.start && selected.start < visible.end {
        let offset = selected.start.saturating_sub(visible.start) as u16;
        frame.render_widget(
            Paragraph::new(Line::styled("▸", HEADING)),
            Rect::new(area.x - 2, area.y + offset, 1, 1),
        );
    }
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
        let labelled;
        let text = if first && item.insight {
            labelled = format!("[Personal insight] {text}");
            &labelled
        } else {
            text
        };
        let style = match (item.number, level) {
            _ if item.insight => HEADING,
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
