//! UI-independent plain-text storage. Keep one live writer per target. Use
//! [`Autosave`] to run blocking saves and directory creation off the UI thread.

mod autosave;
mod markdown;
mod naming;

use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};

use crate::{Phase, StudyTarget};
use markdown::{
    decode_entry, decode_session, encode_entry, encode_session, invalid, session_phase,
};
use naming::{Minute, allocate, default_root, matches_file, slug, target_slug};

pub use autosave::Autosave;

/// Blocking backend for a single target. `Autosave` gives it the latest snapshot.
pub trait TargetStorage {
    fn save(&mut self, target: &StudyTarget) -> io::Result<()>;
}

/// A collection of Markdown targets under a caller-selected data directory.
#[derive(Debug, Clone)]
pub struct MarkdownStore {
    root: PathBuf,
}

impl MarkdownStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Both frontends use the checkout's config regardless of the launch directory.
    pub fn configured() -> io::Result<Self> {
        let path = env::var_os("EH_STUDY_CONFIG")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("eh-study.json"));
        Self::from_config(&path)
    }

    fn from_config(path: &Path) -> io::Result<Self> {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Config {
            data_dir: String,
            use_native_storage: bool,
        }

        let bytes = fs::read(path).map_err(|err| at(path, err))?;
        let config: Config =
            serde_json::from_slice(&bytes).map_err(|err| at(path, invalid(err)))?;
        if config.use_native_storage {
            return Self::for_current_user();
        }
        if config.data_dir.trim().is_empty() {
            return Err(at(path, invalid("data_dir cannot be empty")));
        }
        Ok(Self::new(path.with_file_name(config.data_dir)))
    }

    /// Use a per-user data location, never fall back to the working directory.
    pub fn for_current_user() -> io::Result<Self> {
        default_root().map(Self::new)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Capture target creation time now, without touching the filesystem.
    /// Call when creating the in-memory target, not when first saving it.
    pub fn new_target(&self, target: &StudyTarget) -> StoredTarget {
        self.new_at(target, Minute::from(SystemTime::now()))
    }

    fn new_at(&self, target: &StudyTarget, created: Minute) -> StoredTarget {
        StoredTarget {
            root: self.root.clone(),
            slug: slug(target.title()),
            title: target.title().to_owned(),
            created,
            directory: None,
            entry: None,
            sessions: Vec::new(),
        }
    }

    /// List target directory basenames, newest timestamps first. A missing root
    /// is an empty catalog; individual targets are validated when opened.
    pub fn target_names(&self) -> io::Result<Vec<String>> {
        let entries = match fs::read_dir(&self.root) {
            Ok(entries) => entries,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(err) => return Err(at(&self.root, err)),
        };
        let mut names = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|err| at(&self.root, err))?;
            if let Ok(name) = entry.file_name().into_string()
                && target_slug(&name).is_some()
                && entry
                    .file_type()
                    .map_err(|err| at(&entry.path(), err))?
                    .is_dir()
            {
                names.push(name);
            }
        }
        names.sort_unstable_by(|a, b| b.cmp(a));
        Ok(names)
    }

    /// Read the display title without loading any recall sessions.
    pub fn target_title(&self, name: &str) -> io::Result<String> {
        let (_, slug) =
            target_slug(name).ok_or_else(|| invalid("invalid target directory name"))?;
        let (entry, _) = find_files(&self.root.join(name), slug)?;
        read_markdown(&entry, |text| {
            decode_entry(text).map(|(target, _)| target.title)
        })
    }

    /// Reopen a target by directory basename (not a path). This reads from disk.
    pub fn open_target(&self, name: &str) -> io::Result<(StoredTarget, StudyTarget)> {
        let (created, slug) = target_slug(name).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "invalid target directory name")
        })?;
        let directory = self.root.join(name);
        let (entry, session_files) = find_files(&directory, slug)?;
        let (mut target, paused) = read_markdown(&entry, decode_entry)?;
        let sessions = load_sessions(&mut target, session_files, paused)?;
        let stored = StoredTarget {
            root: self.root.clone(),
            slug: slug.to_owned(),
            title: target.title().to_owned(),
            created,
            directory: Some(directory),
            entry: Some(entry),
            sessions,
        };
        Ok((stored, target))
    }
}

fn find_files(directory: &Path, slug: &str) -> io::Result<(PathBuf, Vec<PathBuf>)> {
    let mut entry = None;
    let mut sessions = Vec::new();
    for item in fs::read_dir(directory).map_err(|err| at(directory, err))? {
        let item = item.map_err(|err| at(directory, err))?;
        let name = item.file_name();
        let Some(name) = name.to_str() else { continue };
        if matches_file(name, "Entry", slug) {
            if entry.replace(item.path()).is_some() {
                return Err(at(directory, invalid("multiple entry files")));
            }
        } else if matches_file(name, "Recite", slug) {
            sessions.push(item.path());
        }
    }
    let entry = entry.ok_or_else(|| {
        at(
            directory,
            io::Error::new(io::ErrorKind::NotFound, "no entry Markdown file"),
        )
    })?;
    Ok((entry, sessions))
}

fn load_sessions(
    target: &mut StudyTarget,
    paths: Vec<PathBuf>,
    paused: bool,
) -> io::Result<Vec<PathBuf>> {
    // Legacy Reading entries used the last session file to determine the mode.
    let use_session_mode = target.phase == Phase::Reading && !paused;
    let mut decoded = Vec::new();
    for path in paths {
        let (number, phase, session) = read_markdown(&path, |text| decode_session(text, target))?;
        decoded.push((number, phase, session, path));
    }
    decoded.sort_unstable_by_key(|item| item.0);
    let count = decoded.len();
    let mut files = Vec::new();
    for (index, (number, phase, session, path)) in decoded.into_iter().enumerate() {
        if number != index + 1 || (index + 1 < count && phase != Phase::Reviewing) {
            return Err(at(&path, invalid("invalid session order or phase")));
        }
        if target.sessions.last().is_some_and(|previous| {
            previous
                .answers()
                .keys()
                .any(|&id| session.answer(id).is_none())
        }) {
            return Err(at(
                &path,
                invalid("session omits a question covered by its predecessor"),
            ));
        }
        if use_session_mode && !session.answers().is_empty() {
            target.phase = phase;
        }
        target.sessions.push(session);
        files.push(path);
    }
    Ok(files)
}

fn read_markdown<T>(path: &Path, decode: impl FnOnce(&str) -> io::Result<T>) -> io::Result<T> {
    fs::read_to_string(path)
        .and_then(|text| decode(&text))
        .map_err(|err| at(path, err))
}

/// Filesystem handle for a target. Save paths are assigned once and reused.
#[derive(Debug)]
pub struct StoredTarget {
    root: PathBuf,
    slug: String,
    title: String,
    created: Minute,
    directory: Option<PathBuf>,
    entry: Option<PathBuf>,
    sessions: Vec<PathBuf>,
}

impl StoredTarget {
    /// `None` until a save has allocated the directory.
    pub fn directory(&self) -> Option<&Path> {
        self.directory.as_deref()
    }

    fn save_with_clock(
        &mut self,
        target: &StudyTarget,
        mut now: impl FnMut() -> Minute,
    ) -> io::Result<()> {
        if target.title() != self.title || target.sessions.len() < self.sessions.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "snapshot does not match the stored target",
            ));
        }
        if self.directory.is_none() {
            fs::create_dir_all(&self.root).map_err(|err| at(&self.root, err))?;
            let stem = format!("{}_{}", self.created, self.slug);
            self.directory = Some(allocate(&self.root, &stem, "", |path| {
                fs::create_dir(path)
            })?);
        }
        self.save_entry(target, &mut now)?;
        self.save_sessions(target, now)
    }

    fn save_entry(&mut self, target: &StudyTarget, now: impl FnOnce() -> Minute) -> io::Result<()> {
        let paused = target.phase == Phase::Reading && !target.sessions.is_empty();
        let text = encode_entry(target, paused);
        if let Some(path) = &self.entry {
            return replace_if_changed(path, &text, |existing| {
                decode_entry(existing)
                    .is_ok_and(|(entry, paused)| encode_entry(&entry, paused) == text)
            });
        }
        let now = now();
        let path = self
            .directory
            .as_ref()
            .unwrap()
            .join(format!("{now}_Questions_Entry_{}.md", self.slug));
        write_markdown(&path, &text, false).map_err(|err| at(&path, err))?;
        self.entry = Some(path);
        Ok(())
    }

    fn save_sessions(
        &mut self,
        target: &StudyTarget,
        mut now: impl FnMut() -> Minute,
    ) -> io::Result<()> {
        // Only the last stored session can have changed. Seal it before publishing
        // any new sessions, so each successful file write leaves reopenable state.
        if let Some(index) = self.sessions.len().checked_sub(1) {
            let text = encode_session(target, index);
            replace_if_changed(&self.sessions[index], &text, |existing| {
                decode_session(existing, target).is_ok_and(|(number, phase, session)| {
                    number == index + 1
                        && phase == session_phase(target, index)
                        && session == target.sessions()[index]
                })
            })?;
        }
        let dir = self.directory.as_ref().unwrap();
        for index in self.sessions.len()..target.sessions.len() {
            let text = encode_session(target, index);
            let stem = format!("{}_Questions_Recite_{}", now(), self.slug);
            self.sessions.push(allocate(dir, &stem, ".md", |path| {
                write_markdown(path, &text, false)
            })?);
        }
        Ok(())
    }
}

impl TargetStorage for StoredTarget {
    fn save(&mut self, target: &StudyTarget) -> io::Result<()> {
        self.save_with_clock(target, || Minute::from(SystemTime::now()))
    }
}

fn replace_if_changed(
    path: &Path,
    text: &str,
    equivalent: impl FnOnce(&str) -> bool,
) -> io::Result<()> {
    let existing = fs::read(path).map_err(|err| at(path, err))?;
    // Preserve formatting from reopened Markdown if the study data is unchanged.
    if existing == text.as_bytes() || std::str::from_utf8(&existing).is_ok_and(equivalent) {
        return Ok(());
    }
    write_markdown(path, text, true).map_err(|err| at(path, err))
}

fn write_markdown(path: &Path, text: &str, replace: bool) -> io::Result<()> {
    // Avoid preparing a temporary file for a known collision; the publish
    // operation still checks for races with another creator.
    if !replace && path.try_exists()? {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    file.write_all(text.as_bytes())?;
    file.as_file().sync_all()?;
    if replace {
        file.persist(path)?;
    } else {
        file.persist_noclobber(path)?;
    }
    Ok(())
}

fn at(path: &Path, err: io::Error) -> io::Error {
    io::Error::new(err.kind(), format!("{}: {err}", path.display()))
}

#[cfg(test)]
mod tests;
