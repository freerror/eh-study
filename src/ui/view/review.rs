use eh_study::{EntryBullet, Question, Rating, ReciteAnswer};
use ratatui::{
    Frame,
    style::{Color, Modifier, Style},
    text::Line,
};

use super::{
    Row,
    chrome::{chrome, draw_top},
    draw_single, item_lines,
};
use crate::ui::{
    outline::{Item, Location, bullets, recall_items},
    review::{ReviewScreen, similarity},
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
        "Esc: done editing | Enter: new line | Arrows: cursor | Ctrl+C: quit"
    } else {
        "↑/↓: question | ←/→ or 1–5: rate | n: edit notes | Tab: modes | Esc: targets | PgUp/PgDn: scroll | s: recite again | q: quit"
    };
    let title = markdown_heading(study.target.title()).0;
    let header = format!(
        "Reviewing: {title} · Session {} · Question {}/{}",
        study.target.sessions().len(),
        review.selected + 1,
        questions.len()
    );
    let mut area = chrome::<()>(frame, &header, help, status, None);
    let rating = rating_lines(answer.review.rating, area.width);
    let fixed = area.height.saturating_sub(1);
    let row = review_row(question, answer, review, area.width);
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
}

fn review_row(
    question: &Question,
    answer: &ReciteAnswer,
    review: &ReviewScreen,
    width: u16,
) -> Row {
    let location = Location {
        question: question.id,
        path: Vec::new(),
    };
    let mut body = item_lines(
        &Item {
            location: location.clone(),
            number: review.selected + 1,
            text: &question.prompt,
        },
        width,
    );
    let entry_style = Style::new().add_modifier(Modifier::DIM);
    body.extend(
        lines("Entry answer:", width)
            .into_iter()
            .map(|line| line.style(entry_style)),
    );
    let mut entry = Vec::new();
    bullets(&mut entry, &question.entry, location.clone());
    if entry.is_empty() {
        body.extend(
            lines("(none)", width)
                .into_iter()
                .map(|line| line.style(entry_style)),
        );
    }
    for item in &entry {
        body.extend(item_lines(item, width).into_iter().map(|line| {
            // Use the terminal's foreground rather than a fixed gray against an unknown background.
            let style = entry_style.add_modifier(line.style.add_modifier);
            line.style(style)
        }));
    }
    body.extend(lines("Recited answer:", width));
    let mut recall = Vec::new();
    recall_items(&mut recall, answer, location);
    let recall_text = recall
        .iter()
        .map(|item| item.text)
        .collect::<Vec<_>>()
        .join("\n");
    if recall_text.trim().is_empty() {
        body.extend(lines("(none)", width));
    } else {
        body.extend(recall.iter().flat_map(|item| item_lines(item, width)));
    }
    body.extend(advisory_lines(&question.entry, &recall_text, width));
    body.push(Line::raw(""));
    body.extend(lines("Notes — mistakes or points to revisit:", width));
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

fn nonblank(text: &str) -> &str {
    if text.trim().is_empty() {
        "(none)"
    } else {
        text
    }
}

fn advisory_lines(entry: &[EntryBullet], recall: &str, width: u16) -> Vec<Line<'static>> {
    let (label, color) = match similarity(entry, recall) {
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
