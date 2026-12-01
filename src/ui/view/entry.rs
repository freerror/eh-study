use ratatui::{Frame, layout::Rect, style::Modifier, text::Line, widgets::Paragraph};
use unicode_width::UnicodeWidthStr;

use super::{Edit, Row, draw_rows, item_lines, item_prefix};
use crate::ui::{
    draft::Draft,
    outline::items,
    study::StudyScreen,
    text::{input_lines, lines},
};

pub(super) fn render(frame: &mut Frame<'_>, area: Rect, study: &mut StudyScreen) {
    let items = items(&study.target);
    if items.is_empty() && study.draft.is_none() {
        frame.render_widget(
            Paragraph::new(lines(
                "Survey your target and add a question (a).",
                area.width,
            )),
            area,
        );
        return;
    }
    let added_question = study.draft.as_ref().and_then(|draft| {
        (draft.action.is_insert() && draft.action.number_and_depth().0 > 0)
            .then_some(draft.action.row)
    });
    let mut rows: Vec<Row> = items
        .into_iter()
        .enumerate()
        .map(|(index, mut item)| {
            if added_question.is_some_and(|row| index >= row) {
                item.number += 1;
            }
            item_lines(&item, area.width).into()
        })
        .collect();
    if let Some(draft) = &study.draft {
        let row = editor_row(draft, area.width);
        if draft.action.is_insert() {
            rows.insert(draft.action.row, row);
        } else {
            rows[draft.action.row] = row;
        }
    }
    draw_rows(frame, area, &mut study.view, rows.into_iter());
}

fn editor_row(draft: &Draft<Edit>, width: u16) -> Row {
    let (number, depth) = draft.action.number_and_depth();
    let prefix = item_prefix(number, depth, width.into());
    let columns = prefix.width() as u16;
    let indent = " ".repeat(columns.into());
    let (text, caret) = input_lines(
        &draft.text,
        Some(draft.cursor()),
        width.saturating_sub(columns),
    );
    let lines = text
        .into_iter()
        .enumerate()
        .map(|(index, mut line)| {
            let leading = if index == 0 { &prefix } else { &indent };
            line.spans.insert(0, leading.clone().into());
            line.style(Modifier::REVERSED)
        })
        .collect::<Vec<Line<'static>>>();
    Row {
        lines,
        cursor: caret.map(|(row, col)| (row, columns + col)),
    }
}
