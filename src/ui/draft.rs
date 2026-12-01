use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

pub(super) fn save_key(key: KeyEvent) -> bool {
    key.code == KeyCode::Esc || control_key(key, 's')
}

fn control_key(key: KeyEvent, letter: char) -> bool {
    key.code == KeyCode::Char(letter) && key.modifiers == KeyModifiers::CONTROL
}

pub(super) enum DraftEvent {
    Continue,
    Submit,
    Cancel,
}

pub(super) struct Draft<A> {
    pub action: A,
    pub text: String,
    cursor: usize,
}

impl<A> Draft<A> {
    pub fn new(action: A, text: &str) -> Self {
        Self {
            action,
            text: text.into(),
            cursor: text.len(),
        }
    }

    pub fn key(&mut self, key: KeyEvent) -> DraftEvent {
        if key.code == KeyCode::Enter || save_key(key) {
            return DraftEvent::Submit;
        }
        if control_key(key, 'g') {
            return DraftEvent::Cancel;
        }
        self.edit(key);
        DraftEvent::Continue
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Edit in place; return true only when the answer text changes.
    pub fn multiline_key(&mut self, key: KeyEvent) -> bool {
        let (start, end) = self.line_bounds();
        match key.code {
            KeyCode::Enter => {
                self.insert('\n');
                return true;
            }
            KeyCode::Home => self.cursor = start,
            KeyCode::End => self.cursor = end,
            KeyCode::Up if start > 0 => {
                let previous = self.text[..start - 1].rfind('\n').map_or(0, |i| i + 1);
                self.move_to_line(previous, start - 1, start);
            }
            KeyCode::Down if end < self.text.len() => {
                let next = end + 1;
                let next_end = self.text[next..]
                    .find('\n')
                    .map_or(self.text.len(), |i| next + i);
                self.move_to_line(next, next_end, start);
            }
            _ => return self.edit(key),
        }
        false
    }

    fn line_bounds(&self) -> (usize, usize) {
        let (before, after) = self.text.split_at(self.cursor);
        let start = before.rfind('\n').map_or(0, |i| i + 1);
        let end = after
            .find('\n')
            .map_or(self.text.len(), |i| self.cursor + i);
        (start, end)
    }

    fn move_to_line(&mut self, start: usize, end: usize, current_start: usize) {
        let mut columns = self.text[current_start..self.cursor].width();
        self.cursor = start;
        for grapheme in self.text[start..end].graphemes(true) {
            let size = grapheme.width();
            if size > columns {
                break;
            }
            columns -= size;
            self.cursor += grapheme.len();
        }
    }

    fn edit(&mut self, key: KeyEvent) -> bool {
        match key.code {
            KeyCode::Left => self.cursor = self.previous(),
            KeyCode::Right => self.cursor = self.next(),
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = self.text.len(),
            KeyCode::Backspace if self.cursor > 0 => {
                let start = self.previous();
                self.text.drain(start..self.cursor);
                self.cursor = start;
                return true;
            }
            KeyCode::Delete if self.cursor < self.text.len() => {
                self.text.drain(self.cursor..self.next());
                return true;
            }
            KeyCode::Char(c)
                if !c.is_control()
                    && !key
                        .modifiers
                        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                self.insert(c);
                return true;
            }
            _ => {}
        }
        false
    }

    fn insert(&mut self, c: char) {
        self.text.insert(self.cursor, c);
        self.cursor += c.len_utf8();
    }

    fn previous(&self) -> usize {
        self.text[..self.cursor]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(start, _)| start)
    }

    fn next(&self) -> usize {
        self.cursor
            + self.text[self.cursor..]
                .graphemes(true)
                .next()
                .map_or(0, str::len)
    }

    /// A one-row window around the insertion point, in terminal columns.
    pub fn window(&self, width: u16) -> (String, u16) {
        let (before, after) = self.text.split_at(self.cursor);
        let before = before.replace(['\n', '\r'], "↵").replace('\t', " ");
        let mut columns = 0;
        let mut start = before.len();
        for (index, grapheme) in before.grapheme_indices(true).rev() {
            let size = grapheme.width();
            if columns + size >= usize::from(width) {
                break;
            }
            columns += size;
            start = index;
        }
        let after = after.replace(['\n', '\r'], "↵").replace('\t', " ");
        (format!("{}{after}", &before[start..]), columns as u16)
    }
}
