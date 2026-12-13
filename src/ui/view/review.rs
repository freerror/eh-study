use eh_study::{
    Question, Rating, ReciteAnswer,
    outline::{outline_similarity, recall_outline},
};
use ratatui::{
    Frame,
    style::{Color, Modifier},
    text::Line,
};

use super::{
    MODE_HELP, NAV, Row,
    chrome::{HEADING, MUTED, chrome, draw_top},
    draw_single, item_lines, study_header,
};
use crate::ui::{
    outline::{Item, Location, bullets},
    review::ReviewScreen,
    study::StudyScreen,
    text::{input_lines, lines, markdown_heading},
};

pub(super) fn render(frame: &mut Frame<'_>, study: &mut StudyScreen, status: Option<&str>) {
    let review = &mut study.review;
    let questions = study.target.session_questions();
    let Some(question) = questions.get(review.selected) else {
        return;
    };
    let Some(answer) = study
        .target
        .sessions()
        .last()
        .and_then(|session| session.answer(question.id))
    else {
        return;
    };
    let help = if review.notes.is_some() {
        "Esc/Ctrl+S: save | Enter: new line | Arrows: cursor | Ctrl+C: quit".into()
    } else {
        format!(
            "1–5: rate | n: edit notes | s: finish session | {MODE_HELP} | Esc: targets | q: quit | {NAV}"
        )
    };
    let title = markdown_heading(study.target.title()).0;
    let header = format!(
        "Reviewing: {title} · Session {} · Question {}/{}",
        study.target.sessions().len(),
        review.selected + 1,
        questions.len()
    );
    let mut area = chrome::<()>(
        frame,
        study_header(&header, study.target.phase()),
        &help,
        status,
        None,
    );
    let rating = rating_lines(answer.review.rating, area.width);
    let fixed = area.height.saturating_sub(1);
    let row = review_row(question, answer, review, area);
    if rating.len() <= usize::from(fixed) {
        draw_top(frame, &mut area, rating, fixed);
        draw_single(frame, area, &mut review.view, row);
    } else {
        // Keep the rating reachable even when the terminal has no room for pinned controls.
        let offset = rating.len();
        let row = Row {
            lines: rating.into_iter().chain(row.lines).collect(),
            cursor: row.cursor.map(|(line, col)| (line + offset, col)),
        };
        draw_single(frame, area, &mut review.view, row);
    }
}

fn rating_lines(rating: Option<Rating>, width: u16) -> Vec<Line<'static>> {
    let current = rating.map(Rating::value);
    let track = (1..=5)
        .map(|value| {
            if current == Some(value) {
                format!("[{value}]")
            } else {
                value.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("─");
    let label = current.map_or_else(|| "unrated".to_owned(), |value| format!("{value}/5"));
    lines(&format!("Rating: {label} {track} (5 = satisfied)"), width)
        .into_iter()
        .map(|line| line.style(Modifier::BOLD))
        .collect()
}

fn review_row(
    question: &Question,
    answer: &ReciteAnswer,
    review: &ReviewScreen,
    area: ratatui::layout::Rect,
) -> Row {
    let width = area.width;
    let location = Location {
        question: question.id,
        path: Vec::new(),
    };
    let mut body = item_lines(
        &Item {
            location: location.clone(),
            number: review.selected + 1,
            text: &question.prompt,
            insight: false,
        },
        width,
    );
    let spacious = area.height >= 14;
    section(&mut body, "Entry answer:", width, spacious);
    let mut entry = Vec::new();
    bullets(&mut entry, &question.entry, location.clone());
    if entry.is_empty() {
        body.extend(
            lines("(none)", width)
                .into_iter()
                .map(|line| line.style(MUTED)),
        );
    }
    for item in &entry {
        body.extend(item_lines(item, width).into_iter().map(|line| {
            // Use the terminal's foreground rather than a fixed gray against an unknown background.
            let style = MUTED.add_modifier(line.style.add_modifier);
            line.style(style)
        }));
    }
    section(&mut body, "Recited answer:", width, spacious);
    let outline = recall_outline(answer);
    let mut recall = Vec::new();
    bullets(&mut recall, &outline, location);
    if recall
        .iter()
        .all(|item| item.text.trim().is_empty() && !item.insight)
    {
        body.extend(lines("(none)", width));
    } else {
        body.extend(recall.iter().flat_map(|item| item_lines(item, width)));
    }
    let score = outline_similarity(&question.entry, &outline);
    body.extend(advisory_lines(score, width));
    section(
        &mut body,
        "Notes — mistakes or points to revisit:",
        width,
        true,
    );
    let (notes, caret) = match &review.notes {
        Some(editor) => input_lines(&editor.text, Some(editor.cursor()), width),
        None => (lines(nonblank(&answer.review.notes), width), None),
    };
    let cursor = caret.map(|(row, col)| (body.len() + row, col));
    body.extend(notes);
    Row {
        lines: body,
        cursor,
    }
}

fn section(body: &mut Vec<Line<'static>>, label: &str, width: u16, separate: bool) {
    if separate {
        body.push(Line::default());
    }
    body.extend(
        lines(label, width)
            .into_iter()
            .map(|line| line.style(HEADING)),
    );
}

fn nonblank(text: &str) -> &str {
    if text.trim().is_empty() {
        "(none)"
    } else {
        text
    }
}

fn advisory_lines(score: Option<usize>, width: u16) -> Vec<Line<'static>> {
    let (label, color) = match score {
        Some(score @ 70..=100) => (format!("High ({score}%)"), Color::Green),
        Some(score @ 35..=69) => (format!("Moderate ({score}%)"), Color::Cyan),
        Some(score) => (format!("Low ({score}%)"), Color::Yellow),
        None => ("Not comparable (missing words)".into(), Color::Reset),
    };
    lines(&format!("Advisory similarity: {label}"), width)
        .into_iter()
        .map(|line| line.style(color))
        .collect()
}
