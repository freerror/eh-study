use crossterm::event::{KeyCode, KeyEvent};
use eh_study::{EntryBullet, Phase, QuestionId, StudyTarget};

use super::{
    draft::{Draft, DraftEvent},
    outline::{Location, Viewport, items},
    review::ReviewScreen,
};

pub(super) struct StudyScreen {
    pub target: StudyTarget,
    pub view: Viewport,
    pub draft: Option<Draft<Edit>>,
    pub recall: Option<Draft<QuestionId>>,
    pub review: ReviewScreen,
    pub notice: Option<String>,
}

pub(super) enum Edit {
    Question,
    Add(Location),
    Replace(Location),
}

impl Edit {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Question => "New question",
            Self::Add(location) if location.path.is_empty() => "New answer bullet",
            Self::Add(_) => "New nested bullet",
            Self::Replace(_) => "Edit answer bullet",
        }
    }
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
        }
    }

    pub fn is_editing(&self) -> bool {
        self.draft.is_some() || self.recall.is_some() || self.review.notes.is_some()
    }

    /// Handle one key without terminal or filesystem I/O. True means the study
    /// changed and the caller should schedule a snapshot.
    pub fn key(&mut self, key: KeyEvent) -> bool {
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
                self.notice = self.target.begin_reading().err().map(|err| err.to_string());
                return self.notice.is_none();
            }
            KeyCode::Char('a') if self.target.phase() == Phase::Survey => {
                self.start_draft(Edit::Question, "");
            }
            KeyCode::Char(c @ ('a' | 'n' | 'e')) if self.target.phase() == Phase::Reading => {
                self.start_entry_edit(c);
            }
            _ => {}
        }
        false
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

        let questions = self.target.questions();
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

    fn start_entry_edit(&mut self, command: char) {
        let outline = items(&self.target);
        let Some(item) = outline.get(self.view.selected) else {
            return;
        };
        let mut location = item.location.clone();
        match command {
            'a' => {
                location.path.clear();
                self.start_draft(Edit::Add(location), "");
            }
            'n' if !location.path.is_empty() => self.start_draft(Edit::Add(location), ""),
            'e' if !location.path.is_empty() => {
                let text = item.text.to_owned();
                self.start_draft(Edit::Replace(location), &text);
            }
            _ => self.notice = Some("Select a bullet first (↑/↓).".into()),
        }
    }

    fn start_draft(&mut self, edit: Edit, text: &str) {
        self.draft = Some(Draft::new(edit, text));
        self.notice = None;
    }

    fn submit(&mut self) -> bool {
        let draft = self.draft.take().unwrap();
        match apply(&mut self.target, &draft) {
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

fn apply(target: &mut StudyTarget, draft: &Draft<Edit>) -> Result<Location, String> {
    let text = &draft.text;
    let location = match &draft.action {
        Edit::Question => {
            let question = target
                .add_question(text.as_str())
                .map_err(|e| e.to_string())?;
            return Ok(Location {
                question,
                path: Vec::new(),
            });
        }
        Edit::Add(location) | Edit::Replace(location) => location,
    };
    if text.trim().is_empty() {
        return Err("Answer bullet must not be blank.".into());
    }
    let mut location = location.clone();
    let mut entry = target
        .question(location.question)
        .ok_or("Question no longer exists.")?
        .entry
        .clone();
    if matches!(draft.action, Edit::Add(_)) {
        let children = children_at(&mut entry, &location.path).ok_or("Bullet no longer exists.")?;
        location.path.push(children.len());
        children.push(EntryBullet {
            text: text.clone(),
            children: Vec::new(),
        });
    } else {
        let (index, parent) = location.path.split_last().ok_or("Select a bullet first.")?;
        let bullet = children_at(&mut entry, parent)
            .and_then(|children| children.get_mut(*index))
            .ok_or("Bullet no longer exists.")?;
        bullet.text.clone_from(text);
    }
    target
        .set_entry(location.question, entry)
        .map_err(|e| e.to_string())?;
    Ok(location)
}

fn children_at<'a>(
    mut entry: &'a mut Vec<EntryBullet>,
    path: &[usize],
) -> Option<&'a mut Vec<EntryBullet>> {
    for &index in path {
        entry = &mut entry.get_mut(index)?.children;
    }
    Some(entry)
}
