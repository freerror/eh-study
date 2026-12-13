//! Study workflow and persistence shared by terminal, desktop, or web clients.

pub mod outline;
mod session;
pub mod storage;

use std::{collections::BTreeSet, error::Error, fmt};

pub use session::{InvalidRating, Rating, ReciteAnswer, ReciteSession, Review};

/// An append-only identifier scoped to the study target that issued it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QuestionId(usize);

#[cfg_attr(
    feature = "web",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Phase {
    Survey,
    Reading,
    Reciting,
    Reviewing,
}

/// One answer bullet, with its nested bullets in display order.
#[cfg_attr(feature = "web", derive(serde::Serialize))]
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EntryBullet {
    pub text: String,
    pub children: Vec<EntryBullet>,
    /// Only this recall bullet is an insight, not its children.
    pub insight: bool,
}

impl EntryBullet {
    pub fn new(text: impl Into<String>, children: Vec<Self>) -> Self {
        Self {
            text: text.into(),
            children,
            insight: false,
        }
    }

    fn has_insight(&self) -> bool {
        self.insight || self.children.iter().any(Self::has_insight)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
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
    InsightInEntry,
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
            Self::InsightInEntry => f.write_str("only recall bullets can be personal insights"),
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

/// A study target with a freely selectable mode and a history of recall sessions.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StudyTarget {
    title: String,
    source: String,
    phase: Phase,
    questions: Vec<Question>,
    deleted_questions: BTreeSet<QuestionId>,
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
            source: String::new(),
            phase: Phase::Survey,
            questions: Vec::new(),
            deleted_questions: BTreeSet::new(),
            sessions: Vec::new(),
        })
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    /// Free-form reference material, independent of questions and recall sessions.
    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn set_source(&mut self, source: impl Into<String>) {
        self.source = source.into();
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn questions(&self) -> &[Question] {
        &self.questions
    }

    pub fn question(&self, id: QuestionId) -> Option<&Question> {
        self.questions.iter().find(|question| question.id == id)
    }

    /// Sessions in creation order; the last is the current one in Reciting or Reviewing.
    pub fn sessions(&self) -> &[ReciteSession] {
        &self.sessions
    }

    /// Questions covered by the latest session. Questions added afterward are
    /// included only when a fresh session starts.
    pub fn session_questions(&self) -> Vec<&Question> {
        let Some(session) = self.sessions.last() else {
            return Vec::new();
        };
        self.questions
            .iter()
            .filter(|question| session.answer(question.id).is_some())
            .collect()
    }

    /// Change modes without discarding work. Reciting and Reviewing reuse the
    /// latest session, creating one if none exists.
    pub fn switch_mode(&mut self, phase: Phase) -> Result<(), StudyError> {
        if phase != Phase::Survey && self.questions.is_empty() {
            return Err(StudyError::NoQuestions);
        }
        if matches!(phase, Phase::Reciting | Phase::Reviewing)
            && self
                .sessions
                .last()
                .is_none_or(|session| session.answers().is_empty())
        {
            self.add_recite_session();
        }
        self.phase = phase;
        Ok(())
    }

    pub fn add_question(&mut self, prompt: impl Into<String>) -> Result<QuestionId, StudyError> {
        self.insert_question_after(self.questions.last().map(|question| question.id), prompt)
    }

    /// Insert after a question, or at the start if no anchor is given.
    /// Display order changes but existing question IDs do not.
    pub fn insert_question_after(
        &mut self,
        after: Option<QuestionId>,
        prompt: impl Into<String>,
    ) -> Result<QuestionId, StudyError> {
        self.require_phase(&[Phase::Survey])?;
        let index = match after {
            Some(id) => {
                self.questions
                    .iter()
                    .position(|question| question.id == id)
                    .ok_or(StudyError::UnknownQuestion(id))?
                    + 1
            }
            None => 0,
        };
        let prompt = prompt.into();
        if prompt.trim().is_empty() {
            return Err(StudyError::EmptyQuestion);
        }
        let id = QuestionId(self.questions.len() + self.deleted_questions.len());
        self.questions.insert(
            index,
            Question {
                id,
                prompt,
                entry: Vec::new(),
            },
        );
        Ok(id)
    }

    /// Remove a question, its entry, and its answers from active study and review.
    /// Keep the retired ID so old session files remain readable without ID reuse.
    pub fn delete_question(&mut self, id: QuestionId) -> Result<(), StudyError> {
        self.require_phase(&[Phase::Survey])?;
        let index = self
            .questions
            .iter()
            .position(|question| question.id == id)
            .ok_or(StudyError::UnknownQuestion(id))?;
        self.questions.remove(index);
        self.deleted_questions.insert(id);
        for session in &mut self.sessions {
            session.remove_answer(id);
        }
        Ok(())
    }

    /// Change the wording in Survey without replacing the question or its answers.
    pub fn set_question_prompt(
        &mut self,
        id: QuestionId,
        prompt: impl Into<String>,
    ) -> Result<(), StudyError> {
        self.require_phase(&[Phase::Survey])?;
        let prompt = prompt.into();
        if prompt.trim().is_empty() {
            return Err(StudyError::EmptyQuestion);
        }
        self.questions
            .iter_mut()
            .find(|question| question.id == id)
            .ok_or(StudyError::UnknownQuestion(id))?
            .prompt = prompt;
        Ok(())
    }

    pub fn begin_reading(&mut self) -> Result<(), StudyError> {
        self.require_phase(&[Phase::Survey])?;
        self.switch_mode(Phase::Reading)
    }

    /// Replace a question's entry without changing the caller's bullet order.
    pub fn set_entry(&mut self, id: QuestionId, entry: Vec<EntryBullet>) -> Result<(), StudyError> {
        self.require_phase(&[Phase::Reading])?;
        if entry.iter().any(EntryBullet::has_insight) {
            return Err(StudyError::InsightInEntry);
        }
        self.questions
            .iter_mut()
            .find(|question| question.id == id)
            .ok_or(StudyError::UnknownQuestion(id))?
            .entry = entry;
        Ok(())
    }

    /// Start a blank session. Neither entries nor prior reviews have to be complete.
    pub fn start_recite(&mut self) -> Result<(), StudyError> {
        self.require_phase(&[Phase::Reading, Phase::Reviewing])?;
        self.add_recite_session();
        self.phase = Phase::Reciting;
        Ok(())
    }

    fn add_recite_session(&mut self) {
        self.sessions.push(ReciteSession::new(
            self.questions.iter().map(|question| question.id),
        ));
    }

    pub fn set_recall(
        &mut self,
        id: QuestionId,
        recall: impl Into<String>,
    ) -> Result<(), StudyError> {
        self.require_phase(&[Phase::Reciting])?;
        let answer = self.current_answer_mut(id)?;
        answer.recall = recall.into();
        answer.recall_bullets.clear();
        Ok(())
    }

    /// Replace the current recall with an outline, leaving its review intact.
    pub fn set_recall_outline(
        &mut self,
        id: QuestionId,
        bullets: Vec<EntryBullet>,
    ) -> Result<(), StudyError> {
        self.require_phase(&[Phase::Reciting])?;
        let answer = self.current_answer_mut(id)?;
        answer.recall.clear();
        answer.recall_bullets = bullets;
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
