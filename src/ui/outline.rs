use std::ops::Range;

use eh_study::{EntryBullet, Phase, QuestionId, ReciteAnswer, StudyTarget};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Location {
    pub question: QuestionId,
    /// Child indexes from the entry root; empty for the question itself.
    pub path: Vec<usize>,
}

pub(super) struct Item<'a> {
    pub location: Location,
    pub number: usize,
    pub text: &'a str,
    pub insight: bool,
}

pub(super) fn items(target: &StudyTarget) -> Vec<Item<'_>> {
    let mut items = Vec::new();
    let session = target.sessions().last();
    let questions: Vec<_> = if target.phase() == Phase::Reciting {
        target.session_questions()
    } else {
        target.questions().iter().collect()
    };
    for (index, question) in questions.into_iter().enumerate() {
        let location = Location {
            question: question.id,
            path: Vec::new(),
        };
        items.push(Item {
            location: location.clone(),
            number: index + 1,
            text: &question.prompt,
            insight: false,
        });
        match target.phase() {
            Phase::Reading => bullets(&mut items, &question.entry, location),
            Phase::Reciting => {
                if let Some(answer) = session.and_then(|session| session.answer(question.id)) {
                    recall_items(&mut items, answer, location);
                }
            }
            _ => {}
        }
    }
    items
}

pub(super) fn recall_items<'a>(
    items: &mut Vec<Item<'a>>,
    answer: &'a ReciteAnswer,
    mut location: Location,
) {
    if !answer.recall.is_empty() {
        // Present legacy prose as one bullet; do not parse literal list markers.
        location.path.push(0);
        items.push(Item {
            location,
            number: 0,
            text: &answer.recall,
            insight: false,
        });
    } else {
        bullets(items, answer.recall_bullets(), location);
    }
}

pub(super) fn bullets<'a>(
    items: &mut Vec<Item<'a>>,
    entry: &'a [EntryBullet],
    mut location: Location,
) {
    for (index, bullet) in entry.iter().enumerate() {
        location.path.push(index);
        items.push(Item {
            location: location.clone(),
            number: 0,
            text: &bullet.text,
            insight: bullet.insight,
        });
        bullets(items, &bullet.children, location.clone());
        location.path.pop();
    }
}

#[derive(Default)]
pub(super) struct Viewport {
    pub selected: usize,
    top: usize,
    follow: bool,
    page: isize,
}

impl Viewport {
    pub fn select(&mut self, index: usize) {
        self.selected = index;
        self.follow = true;
    }

    pub fn step(&mut self, direction: isize, count: usize) {
        self.select(
            self.selected
                .saturating_add_signed(direction)
                .min(count.saturating_sub(1)),
        );
    }

    pub fn page(&mut self, direction: isize) {
        self.page = direction;
    }

    /// `starts` includes a sentinel at the end of the last logical item.
    pub fn visible(
        &mut self,
        starts: &[usize],
        height: usize,
        cursor_row: Option<usize>,
    ) -> Range<usize> {
        if starts.len() < 2 || height == 0 {
            return 0..0;
        }
        self.selected = self.selected.min(starts.len() - 2);
        let start = starts[self.selected];
        let end = starts[self.selected + 1];
        let total = *starts.last().unwrap();
        let limit = total.saturating_sub(height);
        self.top = self.top.min(limit);
        if let Some(row) = cursor_row {
            // Follow the insertion point rather than the question heading
            // when a multiline answer is taller than the viewport.
            self.top = self.top.clamp((row + 1).saturating_sub(height), row);
        } else if self.page != 0 {
            let step = height.saturating_sub(1).max(1);
            self.top = if self.page > 0 {
                (self.top + step).min(limit)
            } else {
                self.top.saturating_sub(step)
            };
            if end <= self.top || start >= self.top + height {
                self.selected = starts.partition_point(|&line| line <= self.top) - 1;
            }
        } else if self.follow || end <= self.top || start >= self.top + height {
            if start < self.top || end - start >= height {
                self.top = start.min(limit);
            } else if end > self.top + height {
                self.top = end.saturating_sub(height).min(limit);
            }
        }
        self.follow = false;
        self.page = 0;
        self.top..(self.top + height).min(total)
    }
}
