mod edits;

use crossterm::event::{KeyCode, KeyEvent};
use eh_study::{
    Phase, StudyTarget,
    outline::{BulletEdit, edit_bullet},
};

pub(super) use self::edits::Edit;

use super::{
    draft::{Draft, DraftEvent, save_key},
    navigation,
    outline::{Location, Viewport, items},
    review::ReviewScreen,
};

pub(super) const MODES: [Phase; 4] = [
    Phase::Survey,
    Phase::Reading,
    Phase::Reciting,
    Phase::Reviewing,
];

#[derive(Default)]
pub(super) struct SourceScreen {
    pub view: Viewport,
    pub editor: Option<Draft<()>>,
}

pub(super) struct StudyScreen {
    pub target: StudyTarget,
    pub view: Viewport,
    pub draft: Option<Draft<Edit>>,
    pub review: ReviewScreen,
    pub source: Option<SourceScreen>,
    pub notice: Option<String>,
    pub choosing_mode: bool,
}

impl StudyScreen {
    pub fn new(target: StudyTarget) -> Self {
        Self {
            target,
            view: Viewport::default(),
            draft: None,
            review: ReviewScreen::default(),
            source: None,
            notice: None,
            choosing_mode: false,
        }
    }

    pub fn is_editing(&self) -> bool {
        self.draft.is_some()
            || self.review.notes.is_some()
            || self.source.as_ref().is_some_and(|s| s.editor.is_some())
    }

    pub fn edit_source(&mut self) {
        self.source = Some(SourceScreen {
            view: Viewport::default(),
            editor: Some(Draft::new((), self.target.source())),
        });
    }

    fn source_key(&mut self, key: KeyEvent) -> bool {
        let source = self.source.as_mut().unwrap();
        if let Some(editor) = &mut source.editor {
            if save_key(key) {
                self.source = None;
            } else if editor.multiline_key(key) {
                self.target.set_source(editor.text.clone());
                return true;
            }
        } else {
            match navigation(key).code {
                KeyCode::Esc | KeyCode::Char('i') => self.source = None,
                KeyCode::Char('e') => self.edit_source(),
                KeyCode::Up | KeyCode::PageUp => source.view.page(-1),
                KeyCode::Down | KeyCode::PageDown => source.view.page(1),
                _ => {}
            }
        }
        false
    }

    /// Handle one key without terminal or filesystem I/O. True means the study
    /// changed and the caller should schedule a snapshot.
    pub fn key(&mut self, key: KeyEvent) -> bool {
        if self.source.is_some() {
            return self.source_key(key);
        }
        if self.choosing_mode {
            return self.mode_key(key.code);
        }
        if key.code == KeyCode::Tab && !self.is_editing() {
            self.choosing_mode = true;
            self.notice = None;
            return false;
        }
        if !self.is_editing() {
            if key.code == KeyCode::Char('i') {
                self.source = Some(SourceScreen::default());
                self.notice = None;
                return false;
            }
            let key = navigation(key);
            if matches!(key.code, KeyCode::Left | KeyCode::Right) {
                return self.step_mode(key.code);
            }
            return self.navigate(key);
        }
        if self.target.phase() == Phase::Reviewing {
            return self.review.key(key, &mut self.target, &mut self.notice);
        }
        match self.draft.as_mut().unwrap().key(key) {
            DraftEvent::Continue => false,
            DraftEvent::Cancel => {
                self.draft = None;
                self.notice = None;
                false
            }
            DraftEvent::Submit => self.submit(),
        }
    }

    fn navigate(&mut self, key: KeyEvent) -> bool {
        let phase = self.target.phase();
        if phase == Phase::Reviewing {
            if key.code == KeyCode::Char('s') {
                return self.start_recite();
            }
            return self.review.key(key, &mut self.target, &mut self.notice);
        }
        match key.code {
            KeyCode::Up => self.view.step(-1, items(&self.target).len()),
            KeyCode::Down => self.view.step(1, items(&self.target).len()),
            KeyCode::PageUp => self.view.page(-1),
            KeyCode::PageDown => self.view.page(1),
            KeyCode::Char('d') => return self.delete_selected(),
            KeyCode::Char('p') if phase == Phase::Reciting => return self.toggle_insight(),
            KeyCode::Char('f') if phase == Phase::Reciting => return self.finish_recite(),
            KeyCode::Char('s') if phase == Phase::Reading => {
                return self.start_recite();
            }
            KeyCode::Char('r') if phase == Phase::Survey => {
                return self.change_mode(Phase::Reading);
            }
            KeyCode::Char('a') if phase == Phase::Survey => {
                self.start_draft(Edit::insert_question(&self.target, self.view.selected), "");
            }
            KeyCode::Char('e') if phase == Phase::Survey => {
                self.start_question_edit();
            }
            KeyCode::Char(c @ ('a' | 'n' | 'e'))
                if matches!(phase, Phase::Reading | Phase::Reciting) =>
            {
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
        self.change_mode(phase)
    }

    fn step_mode(&mut self, code: KeyCode) -> bool {
        let index = MODES
            .iter()
            .position(|phase| *phase == self.target.phase())
            .unwrap();
        let next = if code == KeyCode::Left {
            index.checked_sub(1)
        } else {
            Some(index + 1)
        };
        next.and_then(|index| MODES.get(index))
            .is_some_and(|&phase| self.change_mode(phase))
    }

    fn change_mode(&mut self, phase: Phase) -> bool {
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

    fn start_recite(&mut self) -> bool {
        self.notice = self.target.start_recite().err().map(|err| err.to_string());
        if self.notice.is_none() {
            self.view = Viewport::default();
            self.review = ReviewScreen::default();
        }
        self.notice.is_none()
    }

    fn finish_recite(&mut self) -> bool {
        self.notice = self.target.end_recite().err().map(|err| err.to_string());
        self.notice.is_none()
    }

    fn selected_location(&self) -> Option<Location> {
        items(&self.target)
            .get(self.view.selected)
            .map(|item| item.location.clone())
    }

    fn toggle_insight(&mut self) -> bool {
        let Some(location) = self.selected_location() else {
            return false;
        };
        self.notice = edit_bullet(
            &mut self.target,
            (location.question, &location.path),
            BulletEdit::ToggleInsight,
        )
        .err();
        self.notice.is_none()
    }

    fn delete_selected(&mut self) -> bool {
        let row = self.view.selected;
        let Some(location) = self.selected_location() else {
            return false;
        };
        self.notice = edits::delete(&mut self.target, &location).err();
        if self.notice.is_some() {
            return false;
        }
        self.view
            .select(row.min(items(&self.target).len().saturating_sub(1)));
        true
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
