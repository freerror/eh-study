use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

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
        match key.code {
            KeyCode::Enter => return DraftEvent::Submit,
            KeyCode::Esc => return DraftEvent::Cancel,
            KeyCode::Left => self.cursor = self.previous(),
            KeyCode::Right => self.cursor = self.next(),
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = self.text.len(),
            KeyCode::Backspace => {
                let start = self.previous();
                self.text.drain(start..self.cursor);
                self.cursor = start;
            }
            KeyCode::Delete => {
                self.text.drain(self.cursor..self.next());
            }
            KeyCode::Char(c)
                if !c.is_control()
                    && !key
                        .modifiers
                        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                self.text.insert(self.cursor, c);
                self.cursor += c.len_utf8();
            }
            _ => {}
        }
        DraftEvent::Continue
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
