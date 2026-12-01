//! Study workflow and persistence shared by terminal, desktop, or web clients.

mod session;
pub mod storage;

use std::{error::Error, fmt};

pub use session::{InvalidRating, Rating, ReciteAnswer, ReciteSession, Review};

/// An append-only identifier scoped to the study target that issued it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QuestionId(usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Survey,
    Reading,
    Reciting,
    Reviewing,
}

/// One entry bullet, with its nested bullets in display order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryBullet {
    pub text: String,
    pub children: Vec<EntryBullet>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub id: QuestionId,
    pub prompt: String,
    pub entry: Vec<EntryBullet>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StudyError {
    EmptyTitle,
    EmptyQuestion,
    NoQuestions,
    UnknownQuestion(QuestionId),
    WrongPhase {
        actual: Phase,
        allowed: &'static [Phase],
    },
}

impl fmt::Display for StudyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTitle => f.write_str("study target title must not be blank"),
            Self::EmptyQuestion => f.write_str("question prompt must not be blank"),
            Self::NoQuestions => f.write_str("add at least one question before reading"),
            Self::UnknownQuestion(id) => write!(f, "unknown question {id:?}"),
            Self::WrongPhase { actual, allowed } => {
                write!(
                    f,
                    "operation requires one of {allowed:?}, but phase is {actual:?}"
                )
            }
        }
    }
}

impl Error for StudyError {}

/// Survey → Reading → Reciting → Reviewing. Reviewing can start another
/// recitation without changing any earlier session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudyTarget {
    title: String,
    phase: Phase,
    questions: Vec<Question>,
    sessions: Vec<ReciteSession>,
}

impl StudyTarget {
    pub fn new(title: impl Into<String>) -> Result<Self, StudyError> {
        let title = title.into();
        if title.trim().is_empty() {
            return Err(StudyError::EmptyTitle);
        }
        Ok(Self {
            title,
            phase: Phase::Survey,
            questions: Vec::new(),
            sessions: Vec::new(),
        })
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn questions(&self) -> &[Question] {
        &self.questions
    }

    pub fn question(&self, id: QuestionId) -> Option<&Question> {
        self.questions.get(id.0)
    }

    /// Sessions in creation order; the last is the current one in Reciting or Reviewing.
    pub fn sessions(&self) -> &[ReciteSession] {
        &self.sessions
    }

    pub fn add_question(&mut self, prompt: impl Into<String>) -> Result<QuestionId, StudyError> {
        self.require_phase(&[Phase::Survey])?;
        let prompt = prompt.into();
        if prompt.trim().is_empty() {
            return Err(StudyError::EmptyQuestion);
        }
        let id = QuestionId(self.questions.len());
        self.questions.push(Question {
            id,
            prompt,
            entry: Vec::new(),
        });
        Ok(id)
    }

    pub fn begin_reading(&mut self) -> Result<(), StudyError> {
        self.require_phase(&[Phase::Survey])?;
        if self.questions.is_empty() {
            return Err(StudyError::NoQuestions);
        }
        self.phase = Phase::Reading;
        Ok(())
    }

    /// Replace a question's entry without changing the caller's bullet order.
    pub fn set_entry(&mut self, id: QuestionId, entry: Vec<EntryBullet>) -> Result<(), StudyError> {
        self.require_phase(&[Phase::Reading])?;
        self.questions
            .get_mut(id.0)
            .ok_or(StudyError::UnknownQuestion(id))?
            .entry = entry;
        Ok(())
    }

    /// Start a blank session. Neither entries nor prior reviews have to be complete.
    pub fn start_recite(&mut self) -> Result<(), StudyError> {
        self.require_phase(&[Phase::Reading, Phase::Reviewing])?;
        self.sessions.push(ReciteSession::new(
            self.questions.iter().map(|question| question.id),
        ));
        self.phase = Phase::Reciting;
        Ok(())
    }

    pub fn set_recall(
        &mut self,
        id: QuestionId,
        recall: impl Into<String>,
    ) -> Result<(), StudyError> {
        self.require_phase(&[Phase::Reciting])?;
        self.current_answer_mut(id)?.recall = recall.into();
        Ok(())
    }

    pub fn end_recite(&mut self) -> Result<(), StudyError> {
        self.require_phase(&[Phase::Reciting])?;
        self.phase = Phase::Reviewing;
        Ok(())
    }

    /// Replace the current session's review for this question, including any notes.
    pub fn set_review(&mut self, id: QuestionId, review: Review) -> Result<(), StudyError> {
        self.require_phase(&[Phase::Reviewing])?;
        self.current_answer_mut(id)?.review = review;
        Ok(())
    }

    fn current_answer_mut(&mut self, id: QuestionId) -> Result<&mut ReciteAnswer, StudyError> {
        self.sessions
            .last_mut()
            .expect("reciting and reviewing always have a session")
            .answer_mut(id)
            .ok_or(StudyError::UnknownQuestion(id))
    }

    fn require_phase(&self, allowed: &'static [Phase]) -> Result<(), StudyError> {
        if allowed.contains(&self.phase) {
            Ok(())
        } else {
            Err(StudyError::WrongPhase {
                actual: self.phase,
                allowed,
            })
        }
    }
}

#[cfg(test)]
mod tests;
