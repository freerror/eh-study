use std::{collections::BTreeMap, error::Error, fmt};

use crate::{EntryBullet, QuestionId};

/// A learner's satisfaction rating from 1 to 5, where 5 means satisfied.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rating(u8);

impl Rating {
    pub fn value(self) -> u8 {
        self.0
    }
}

impl TryFrom<i32> for Rating {
    type Error = InvalidRating;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            1..=5 => Ok(Self(value as u8)),
            _ => Err(InvalidRating(value)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidRating(pub i32);

impl fmt::Display for InvalidRating {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "rating must be between 1 and 5, got {}", self.0)
    }
}

impl Error for InvalidRating {}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Review {
    pub rating: Option<Rating>,
    pub notes: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct ReciteAnswer {
    /// Legacy free-text recall, empty when the answer is stored as an outline.
    pub recall: String,
    pub(crate) recall_bullets: Vec<EntryBullet>,
    pub review: Review,
}

impl ReciteAnswer {
    pub fn recall_bullets(&self) -> &[EntryBullet] {
        &self.recall_bullets
    }
}

/// Recall and review state for one pass through a target's questions.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReciteSession {
    answers: BTreeMap<QuestionId, ReciteAnswer>,
}

impl ReciteSession {
    pub(crate) fn new(questions: impl IntoIterator<Item = QuestionId>) -> Self {
        Self::from_answers(
            questions
                .into_iter()
                .map(|id| (id, ReciteAnswer::default())),
        )
    }

    pub(crate) fn from_answers(
        answers: impl IntoIterator<Item = (QuestionId, ReciteAnswer)>,
    ) -> Self {
        Self {
            answers: answers.into_iter().collect(),
        }
    }

    /// Includes one answer slot per question at the start of this session, even if recall is blank.
    pub fn answers(&self) -> &BTreeMap<QuestionId, ReciteAnswer> {
        &self.answers
    }

    pub fn answer(&self, id: QuestionId) -> Option<&ReciteAnswer> {
        self.answers.get(&id)
    }

    pub(crate) fn remove_answer(&mut self, id: QuestionId) {
        self.answers.remove(&id);
    }

    pub(crate) fn answer_mut(&mut self, id: QuestionId) -> Option<&mut ReciteAnswer> {
        self.answers.get_mut(&id)
    }
}
