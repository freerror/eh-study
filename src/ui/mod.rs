mod draft;
mod outline;
mod review;
mod study;
mod text;
mod view;

use std::{
    io,
    sync::mpsc::{Receiver, TryRecvError},
    thread::{self, JoinHandle},
    time::Duration,
};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use eh_study::{
    StudyTarget,
    storage::{Autosave, MarkdownStore, StoredTarget},
};
use ratatui::Frame;

use self::{
    draft::{Draft, DraftEvent},
    outline::Viewport,
    study::StudyScreen,
    view::PickerView,
};

fn navigation(mut key: KeyEvent) -> KeyEvent {
    key.code = match key.code {
        KeyCode::Char('h') => KeyCode::Left,
        KeyCode::Char('j') => KeyCode::Down,
        KeyCode::Char('k') => KeyCode::Up,
        KeyCode::Char('l') => KeyCode::Right,
        code => code,
    };
    key
}

const SAVE_DELAY: Duration = Duration::from_millis(400);

pub(crate) struct App {
    store: MarkdownStore,
    picker: Picker,
    active: Option<Active>,
}

#[derive(Default)]
struct Picker {
    names: Vec<String>,
    viewport: Viewport,
    draft: Option<Draft<()>>,
    status: Option<String>,
    job: Option<JoinHandle<io::Result<CatalogUpdate>>>,
}

enum CatalogUpdate {
    Listed(Vec<String>),
    Opened(Box<(StoredTarget, StudyTarget)>),
}

struct Active {
    study: StudyScreen,
    autosave: Autosave<StoredTarget>,
    save_error: Option<String>,
    returning: Option<Receiver<io::Result<()>>>,
}

impl App {
    pub fn new(store: MarkdownStore) -> Self {
        let mut app = Self {
            store,
            picker: Picker::default(),
            active: None,
        };
        app.refresh();
        app
    }

    /// Return false when the user requests a clean exit.
    pub fn key(&mut self, key: KeyEvent) -> bool {
        let editing = self.active.as_ref().map_or_else(
            || self.picker.draft.is_some(),
            |active| active.study.is_editing(),
        );
        if ((key.code == KeyCode::Char('c')) && key.modifiers.contains(KeyModifiers::CONTROL))
            || (!editing && key.code == KeyCode::Char('q'))
            || (!editing && self.active.is_none() && key.code == KeyCode::Esc)
        {
            return false;
        }
        if !editing
            && key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
        {
            return true;
        }
        if let Some(active) = &mut self.active {
            if active.returning.is_none() {
                if !editing
                    && !active.study.choosing_mode
                    && active.study.source.is_none()
                    && key.code == KeyCode::Esc
                {
                    active.request_return();
                } else if active.study.key(key) {
                    active.schedule();
                }
            }
        } else {
            self.picker_key(key);
        }
        true
    }

    fn picker_key(&mut self, key: KeyEvent) {
        if let Some(draft) = &mut self.picker.draft {
            match draft.key(key) {
                DraftEvent::Continue => {}
                DraftEvent::Cancel => {
                    self.picker.draft = None;
                    self.picker.status = None;
                }
                DraftEvent::Submit => self.create(),
            }
            return;
        }
        if self.picker.job.is_some() {
            return;
        }
        match navigation(key).code {
            KeyCode::Char('r') => self.refresh(),
            KeyCode::Char('n') => {
                self.picker.status = None;
                self.picker.draft = Some(Draft::new((), ""));
            }
            KeyCode::Up => self.picker.viewport.step(-1, self.picker.names.len()),
            KeyCode::Down => self.picker.viewport.step(1, self.picker.names.len()),
            KeyCode::PageUp => self.picker.viewport.page(-1),
            KeyCode::PageDown => self.picker.viewport.page(1),
            KeyCode::Enter => {
                if let Some(name) = self
                    .picker
                    .names
                    .get(self.picker.viewport.selected)
                    .cloned()
                {
                    self.catalog_job("Opening target…", move |store| {
                        store
                            .open_target(&name)
                            .map(Box::new)
                            .map(CatalogUpdate::Opened)
                    });
                }
            }
            _ => {}
        }
    }

    fn create(&mut self) {
        let draft = self.picker.draft.as_ref().unwrap();
        let target = match StudyTarget::new(draft.text.as_str()) {
            Ok(target) => target,
            Err(err) => {
                self.picker.status = Some(err.to_string());
                return;
            }
        };
        let storage = self.store.new_target(&target);
        self.activate(storage, target);
        // Saving the new target (even with no questions) makes it reopenable.
        if let Some(active) = &mut self.active {
            active.study.edit_source();
            active.schedule();
        }
    }

    fn refresh(&mut self) {
        self.catalog_job("Loading targets…", |store| {
            store.target_names().map(CatalogUpdate::Listed)
        });
    }

    fn catalog_job(
        &mut self,
        status: &str,
        work: impl FnOnce(MarkdownStore) -> io::Result<CatalogUpdate> + Send + 'static,
    ) {
        let store = self.store.clone();
        match thread::Builder::new()
            .name("study-catalog".into())
            .spawn(move || work(store))
        {
            Ok(job) => {
                self.picker.job = Some(job);
                self.picker.status = Some(status.to_owned());
            }
            Err(err) => self.picker.status = Some(format!("Could not start catalog worker: {err}")),
        }
    }

    fn activate(&mut self, storage: StoredTarget, target: StudyTarget) {
        match Autosave::start(storage, SAVE_DELAY) {
            Ok(autosave) => {
                self.active = Some(Active {
                    study: StudyScreen::new(target),
                    autosave,
                    save_error: None,
                    returning: None,
                });
                self.picker.draft = None;
                self.picker.status = None;
            }
            Err(err) => self.picker.status = Some(format!("Could not start autosave: {err}")),
        }
    }

    /// Poll without waiting for directory reads or disk writes. Returns whether
    /// anything visible to the user changed.
    pub fn poll(&mut self) -> bool {
        if let Some(active) = &mut self.active {
            return match active.return_result() {
                None => active.poll(),
                Some(Ok(())) => {
                    self.active = None;
                    self.refresh();
                    true
                }
                Some(Err(err)) => {
                    active.poll(); // Drain any older autosave status before showing this error.
                    active.save_error = Some(format!(
                        "Save failed; still on target (Esc to retry): {err}"
                    ));
                    true
                }
            };
        }
        if !self
            .picker
            .job
            .as_ref()
            .is_some_and(JoinHandle::is_finished)
        {
            return false;
        }
        let result = self
            .picker
            .job
            .take()
            .unwrap()
            .join()
            .unwrap_or_else(|_| Err(io::Error::other("catalog worker panicked")));
        match result {
            Ok(CatalogUpdate::Listed(names)) => {
                self.picker.names = names;
                self.picker.viewport = Viewport::default();
                self.picker.status = None;
            }
            Ok(CatalogUpdate::Opened(opened)) => {
                let (storage, target) = *opened;
                self.activate(storage, target);
            }
            Err(err) => self.picker.status = Some(format!("Catalog error: {err}")),
        }
        true
    }

    pub fn render(&mut self, frame: &mut Frame<'_>) {
        if let Some(active) = &mut self.active {
            let status = match (&active.save_error, &active.study.notice) {
                (Some(error), Some(notice)) => Some(format!("{error}\n{notice}")),
                (Some(status), None) | (None, Some(status)) => Some(status.clone()),
                (None, None) => None,
            };
            let status = if active.returning.is_some() {
                Some("Saving before returning to targets…")
            } else {
                status.as_deref()
            };
            view::study(frame, &mut active.study, status);
        } else {
            view::picker(
                frame,
                PickerView {
                    names: &self.picker.names,
                    viewport: &mut self.picker.viewport,
                    draft: self.picker.draft.as_ref(),
                    status: self.picker.status.as_deref(),
                },
            );
        }
    }

    pub fn shutdown(self) -> io::Result<()> {
        if let Some(active) = self.active {
            active
                .autosave
                .shutdown()
                .map_err(|err| io::Error::other(format!("Save failed on exit: {err}")))?;
        }
        Ok(())
    }
}

impl Active {
    fn request_return(&mut self) {
        match self.autosave.request_finish() {
            Ok(result) => self.returning = Some(result),
            Err(err) => self.save_error = Some(format!("Could not return to targets: {err}")),
        }
    }

    fn return_result(&mut self) -> Option<io::Result<()>> {
        let result = match self.returning.as_ref()?.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err(io::Error::other("autosave worker stopped")),
        };
        self.returning = None;
        Some(result)
    }

    fn schedule(&mut self) {
        if let Err(err) = self.autosave.schedule(&self.study.target) {
            self.save_error = Some(format!("Save failed: {err}"));
        }
    }

    fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Some(result) = self.autosave.try_result() {
            let status = result.err().map(|err| format!("Save failed: {err}"));
            changed |= self.save_error != status;
            self.save_error = status;
        }
        changed
    }
}

#[cfg(test)]
mod tests;
