use std::collections::BTreeSet;

use crossterm::event::{KeyCode, KeyEvent};
use eh_study::{EntryBullet, Rating, StudyTarget};

use super::{draft::Draft, outline::Viewport};

#[derive(Default)]
pub(super) struct ReviewScreen {
    pub selected: usize,
    pub view: Viewport,
    pub notes: Option<Draft<()>>,
}

impl ReviewScreen {
    pub fn key(
        &mut self,
        key: KeyEvent,
        target: &mut StudyTarget,
        notice: &mut Option<String>,
    ) -> bool {
        let questions = target.session_questions();
        let Some(question) = questions.get(self.selected) else {
            return false;
        };
        let id = question.id;
        let Some(answer) = target
            .sessions()
            .last()
            .and_then(|session| session.answer(id))
        else {
            return false;
        };
        let saved = &answer.review;
        let mut review;
        if let Some(notes) = &mut self.notes {
            if key.code == KeyCode::Esc {
                self.notes = None;
                return false;
            }
            if !notes.multiline_key(key) {
                return false;
            }
            review = eh_study::Review {
                rating: saved.rating,
                notes: notes.text.clone(),
            };
        } else if let Some(rating) = adjusted_rating(key.code, saved.rating) {
            if saved.rating == Some(rating) {
                return false;
            }
            review = saved.clone();
            review.rating = Some(rating);
        } else {
            self.navigate(key.code, questions.len(), &saved.notes);
            return false;
        }
        *notice = target
            .set_review(id, review)
            .err()
            .map(|err| err.to_string());
        notice.is_none()
    }

    fn navigate(&mut self, code: KeyCode, count: usize, notes: &str) {
        let next = match code {
            KeyCode::Up => self.selected.saturating_sub(1),
            KeyCode::Down => (self.selected + 1).min(count - 1),
            KeyCode::PageUp => return self.view.page(-1),
            KeyCode::PageDown => return self.view.page(1),
            KeyCode::Char('n') => {
                self.notes = Some(Draft::new((), notes));
                return;
            }
            _ => return,
        };
        if next != self.selected {
            self.selected = next;
            self.view = Viewport::default();
        }
    }
}

fn adjusted_rating(code: KeyCode, current: Option<Rating>) -> Option<Rating> {
    let current = current.map(|rating| i32::from(rating.value()));
    let value = match code {
        KeyCode::Left => current.map_or(1, |value| value - 1),
        KeyCode::Right => current.map_or(1, |value| value + 1),
        KeyCode::Char(c @ '1'..='5') => i32::from(c as u8 - b'0'),
        _ => return None,
    };
    Rating::try_from(value.clamp(1, 5)).ok()
}

/// Jaccard overlap of distinct lowercase words, including nested entry bullets.
/// Without words on both sides, there is no useful comparison.
pub(super) fn similarity(entry: &[EntryBullet], recall: &str) -> Option<usize> {
    fn collect_entry(entry: &[EntryBullet], words: &mut BTreeSet<String>) {
        for bullet in entry {
            words.extend(tokens(&bullet.text));
            collect_entry(&bullet.children, words);
        }
    }
    let mut expected = BTreeSet::new();
    collect_entry(entry, &mut expected);
    let recalled: BTreeSet<_> = tokens(recall).collect();
    if expected.is_empty() || recalled.is_empty() {
        return None;
    }
    Some(100 * expected.intersection(&recalled).count() / expected.union(&recalled).count())
}

fn tokens(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(str::to_lowercase)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advisory_requires_words_on_both_sides() {
        let entry = [EntryBullet {
            text: "word".into(),
            children: vec![],
        }];
        assert_eq!(similarity(&[], ""), None);
        assert_eq!(similarity(&[], "word"), None);
        assert_eq!(similarity(&entry, " \n!"), None);
    }

    #[test]
    fn advisory_compares_distinct_words_across_nested_bullets() {
        let entry = [EntryBullet {
            text: "# Charge, charge".into(),
            children: vec![EntryBullet {
                text: "CURRENT".into(),
                children: vec![],
            }],
        }];
        assert_eq!(similarity(&entry, "current charge!"), Some(100));
        assert_eq!(similarity(&entry, "charge voltage"), Some(33));
        assert_eq!(similarity(&entry, "resistance"), Some(0));
    }
}
