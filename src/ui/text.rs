use ratatui::text::Line;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// Recognize ATX headings; leave everything else as plain text.
pub(super) fn markdown_heading(text: &str) -> (&str, usize) {
    let rest = text.trim_start_matches(' ');
    let level = rest.bytes().take_while(|&byte| byte == b'#').count();
    let content = &rest[level..];
    if text.len() - rest.len() > 3
        || !(1..=6).contains(&level)
        || (!content.is_empty() && !content.starts_with([' ', '\t']))
    {
        return (text, 0);
    }
    let content = content.trim_end();
    let tail = content.trim_end_matches('#');
    let content = if tail.ends_with([' ', '\t']) {
        tail
    } else {
        content
    };
    (content.trim(), level)
}

pub(super) fn lines(text: &str, width: u16) -> Vec<Line<'static>> {
    text.split('\n')
        .flat_map(|line| wrap(line, width.into()))
        .map(Line::raw)
        .collect()
}

/// Hard-wrap an editor field without collapsing spaces or blank lines. The
/// insertion point is a byte offset; the result locates it in screen columns.
pub(super) fn input_lines(
    text: &str,
    cursor: Option<usize>,
    width: u16,
) -> (Vec<Line<'static>>, Option<(usize, u16)>) {
    let width = usize::from(width.max(1));
    let (mut rows, mut line) = (Vec::new(), String::new());
    let (mut caret, mut col) = (None, 0);
    for (byte, grapheme) in text.grapheme_indices(true) {
        let newline = matches!(grapheme, "\n" | "\r\n");
        let (glyph, size) = if newline {
            ("", 0)
        } else if grapheme.width() > width || grapheme.chars().any(char::is_control) {
            ("�", 1)
        } else {
            (grapheme, grapheme.width())
        };
        if col + size > width {
            rows.push(Line::raw(std::mem::take(&mut line)));
            col = 0;
        }
        if caret.is_none() && cursor.is_some_and(|cursor| byte >= cursor) {
            caret = Some(caret_at(rows.len(), col, width));
        }
        if newline {
            rows.push(Line::raw(std::mem::take(&mut line)));
            col = 0;
        } else {
            line.push_str(glyph);
            col += size;
        }
    }
    if caret.is_none() && cursor.is_some() {
        caret = Some(caret_at(rows.len(), col, width));
    }
    rows.push(Line::raw(line));
    if caret.is_some_and(|(row, _)| row == rows.len()) {
        rows.push(Line::raw(""));
    }
    (rows, caret)
}

fn caret_at(row: usize, col: usize, width: usize) -> (usize, u16) {
    (row + col / width, (col % width) as u16)
}

/// Word-wrap by terminal columns, hard-wrapping individual long words.
pub(super) fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut columns = 0;
    for word in text.split_whitespace() {
        if columns > 0 && columns + 1 + word.width() > width {
            lines.push(std::mem::take(&mut line));
            columns = 0;
        }
        if columns > 0 {
            line.push(' ');
            columns += 1;
        }
        for grapheme in word.graphemes(true) {
            let size = grapheme.width();
            let (grapheme, size) = if size > width {
                ("�", 1)
            } else {
                (grapheme, size)
            };
            if columns + size > width {
                lines.push(std::mem::take(&mut line));
                columns = 0;
            }
            line.push_str(grapheme);
            columns += size;
        }
    }
    lines.push(line);
    lines
}
