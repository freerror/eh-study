mod edits;

use crossterm::event::{KeyCode, KeyEvent};
use eh_study::{Phase, QuestionId, StudyTarget};

pub(super) use self::edits::Edit;

use super::{
    draft::{Draft, DraftEvent},
    outline::{Viewport, items},
    review::ReviewScreen,
};

pub(super) const MODES: [Phase; 4] = [
    Phase::Survey,
    Phase::Reading,
    Phase::Reciting,
    Phase::Reviewing,
];

pub(super) struct StudyScreen {
    pub target: StudyTarget,
    pub view: Viewport,
    pub draft: Option<Draft<Edit>>,
    pub recall: Option<Draft<QuestionId>>,
    pub review: ReviewScreen,
    pub notice: Option<String>,
    pub choosing_mode: bool,
}

impl StudyScreen {
    pub fn new(target: StudyTarget) -> Self {
        Self {
            target,
            view: Viewport::default(),
            draft: None,
            recall: None,
            review: ReviewScreen::default(),
            notice: None,
            choosing_mode: false,
        }
    }

    pub fn is_editing(&self) -> bool {
        self.draft.is_some() || self.recall.is_some() || self.review.notes.is_some()
    }

    /// Handle one key without terminal or filesystem I/O. True means the study
    /// changed and the caller should schedule a snapshot.
    pub fn key(&mut self, key: KeyEvent) -> bool {
        if self.choosing_mode {
            return self.mode_key(key.code);
        }
        if key.code == KeyCode::Tab && !self.is_editing() {
            self.choosing_mode = true;
            self.notice = None;
            return false;
        }
        match self.target.phase() {
            Phase::Reciting => return self.recite_key(key),
            Phase::Reviewing => {
                if self.review.notes.is_none() && key.code == KeyCode::Char('s') {
                    return self.start_recite();
                }
                return self.review.key(key, &mut self.target, &mut self.notice);
            }
            _ => {}
        }
        if let Some(draft) = &mut self.draft {
            return match draft.key(key) {
                DraftEvent::Continue => false,
                DraftEvent::Cancel => {
                    self.draft = None;
                    self.notice = None;
                    false
                }
                DraftEvent::Submit => self.submit(),
            };
        }

        match key.code {
            KeyCode::Up => self.view.step(-1, items(&self.target).len()),
            KeyCode::Down => self.view.step(1, items(&self.target).len()),
            KeyCode::PageUp => self.view.page(-1),
            KeyCode::PageDown => self.view.page(1),
            KeyCode::Char('s') if self.target.phase() == Phase::Reading => {
                return self.start_recite();
            }
            KeyCode::Char('r') if self.target.phase() == Phase::Survey => {
                return self.begin_reading();
            }
            KeyCode::Char('a') if self.target.phase() == Phase::Survey => {
                self.start_draft(Edit::insert_question(&self.target, self.view.selected), "");
            }
            KeyCode::Char('e') if self.target.phase() == Phase::Survey => {
                self.start_question_edit();
            }
            KeyCode::Char(c @ ('a' | 'n' | 'e')) if self.target.phase() == Phase::Reading => {
                self.start_entry_edit(c);
            }
            _ => {}
        }
        false
    }

    fn mode_key(&mut self, code: KeyCode) -> bool {
        let phase = match code {
            KeyCode::Esc | KeyCode::Tab => {
                self.choosing_mode = false;
                self.notice = None;
                return false;
            }
            KeyCode::Char(c @ '1'..='4') => MODES[c as usize - '1' as usize],
            _ => return false,
        };
        let previous = self.target.phase();
        self.notice = self
            .target
            .switch_mode(phase)
            .err()
            .map(|err| err.to_string());
        if self.notice.is_some() {
            return false;
        }
        self.choosing_mode = false;
        if phase != previous {
            self.view = Viewport::default();
            self.review = ReviewScreen::default();
        }
        phase != previous
    }

    fn begin_reading(&mut self) -> bool {
        let question = self
            .target
            .questions()
            .get(self.view.selected)
            .map(|q| q.id);
        self.notice = self.target.begin_reading().err().map(|err| err.to_string());
        if let Some(row) = items(&self.target)
            .iter()
            .position(|item| Some(item.location.question) == question)
        {
            self.view.select(row);
        }
        self.notice.is_none()
    }

    fn start_recite(&mut self) -> bool {
        self.notice = self.target.start_recite().err().map(|err| err.to_string());
        if self.notice.is_none() {
            self.view = Viewport::default();
            self.review = ReviewScreen::default();
        }
        self.notice.is_none()
    }

    fn recite_key(&mut self, key: KeyEvent) -> bool {
        if let Some(editor) = &mut self.recall {
            if key.code == KeyCode::Esc {
                self.recall = None;
                return false;
            }
            if !editor.multiline_key(key) {
                return false;
            }
            self.notice = self
                .target
                .set_recall(editor.action, editor.text.as_str())
                .err()
                .map(|err| err.to_string());
            return self.notice.is_none();
        }

        let questions = self.target.session_questions();
        match key.code {
            KeyCode::Up => self.view.step(-1, questions.len()),
            KeyCode::Down => self.view.step(1, questions.len()),
            KeyCode::PageUp => self.view.page(-1),
            KeyCode::PageDown => self.view.page(1),
            KeyCode::Enter => {
                if let Some(question) = questions.get(self.view.selected)
                    && let Some(answer) = self
                        .target
                        .sessions()
                        .last()
                        .and_then(|s| s.answer(question.id))
                {
                    self.recall = Some(Draft::new(question.id, &answer.recall));
                }
            }
            KeyCode::Char('f') => {
                self.notice = self.target.end_recite().err().map(|err| err.to_string());
                return self.notice.is_none();
            }
            _ => {}
        }
        false
    }

    fn start_question_edit(&mut self) {
        if let Some((edit, text)) = Edit::replace_question(&self.target, self.view.selected) {
            self.draft = Some(Draft::new(edit, text));
            self.notice = None;
        }
    }

    fn start_entry_edit(&mut self, command: char) {
        let outline = items(&self.target);
        if let Some((edit, text)) = Edit::bullet(&outline, self.view.selected, command) {
            self.draft = Some(Draft::new(edit, text));
            self.notice = None;
        } else {
            self.notice = Some("Select a bullet first (↑/↓).".into());
        }
    }

    fn start_draft(&mut self, edit: Edit, text: &str) {
        self.draft = Some(Draft::new(edit, text));
        self.notice = None;
    }

    fn submit(&mut self) -> bool {
        let draft = self.draft.take().unwrap();
        match draft.action.apply(&mut self.target, &draft.text) {
            Ok(location) => {
                if let Some(index) = items(&self.target)
                    .iter()
                    .position(|item| item.location == location)
                {
                    self.view.select(index);
                }
                self.notice = None;
                true
            }
            Err(message) => {
                self.draft = Some(draft);
                self.notice = Some(message);
                false
            }
        }
    }
}
