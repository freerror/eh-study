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
