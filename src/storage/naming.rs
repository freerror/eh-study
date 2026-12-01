use std::{
    env, fmt, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use chrono::{DateTime, NaiveDateTime, Utc};

const TIMESTAMP_FORMAT: &str = "%Y%m%dT%H%M";

#[derive(Debug, Clone)]
pub(super) struct Minute(String);

impl Minute {
    fn parse(text: &str) -> Option<Self> {
        if text.len() != 13
            || !text.bytes().enumerate().all(|(i, b)| {
                if i == 8 {
                    b == b'T'
                } else {
                    b.is_ascii_digit()
                }
            })
        {
            return None;
        }
        NaiveDateTime::parse_from_str(text, TIMESTAMP_FORMAT).ok()?;
        Some(Self(text.to_owned()))
    }
}

impl From<SystemTime> for Minute {
    fn from(time: SystemTime) -> Self {
        Self(
            DateTime::<Utc>::from(time)
                .format(TIMESTAMP_FORMAT)
                .to_string(),
        )
    }
}

impl fmt::Display for Minute {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

pub(super) fn default_root() -> io::Result<PathBuf> {
    fn absolute_var(key: &str) -> Option<PathBuf> {
        env::var_os(key)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    }

    let base = if cfg!(windows) {
        absolute_var("LOCALAPPDATA")
    } else {
        absolute_var("XDG_DATA_HOME")
            .or_else(|| absolute_var("HOME").map(|p| p.join(".local/share")))
    };
    base.map(|p| p.join("eh-study")).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "no absolute per-user data directory; supply a storage root",
        )
    })
}

pub(super) fn slug(title: &str) -> String {
    let mut words = title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty());
    let Some(first) = words.next() else {
        return "Study_target".into();
    };
    let mut slug: String = first
        .chars()
        .chain(words.flat_map(|word| std::iter::once('_').chain(word.chars())))
        .take(48)
        .collect();
    if slug.ends_with('_') {
        slug.pop();
    }
    slug
}

fn split_collision(stem: &str) -> Option<&str> {
    if let Some((base, suffix)) = stem.rsplit_once('-') {
        let number: usize = suffix.parse().ok()?;
        (number >= 2 && suffix == number.to_string()).then_some(base)
    } else {
        Some(stem)
    }
}

pub(super) fn target_slug(name: &str) -> Option<(Minute, &str)> {
    let (time, rest) = name.split_once('_')?;
    let candidate = split_collision(rest)?;
    (slug(candidate) == candidate).then_some((Minute::parse(time)?, candidate))
}

pub(super) fn matches_file(name: &str, purpose: &str, slug: &str) -> bool {
    let Some((time, stem)) = name
        .strip_suffix(".md")
        .and_then(|name| name.split_once('_'))
    else {
        return false;
    };
    let expected = format!("Questions_{purpose}_{slug}");
    let base = if purpose == "Recite" {
        split_collision(stem)
    } else {
        Some(stem)
    };
    base == Some(expected.as_str()) && Minute::parse(time).is_some()
}

pub(super) fn allocate(
    dir: &Path,
    stem: &str,
    extension: &str,
    mut create: impl FnMut(&Path) -> io::Result<()>,
) -> io::Result<PathBuf> {
    for number in 1..=usize::MAX {
        let name = if number == 1 {
            format!("{stem}{extension}")
        } else {
            format!("{stem}-{number}{extension}")
        };
        let path = dir.join(name);
        match create(&path) {
            Ok(()) => return Ok(path),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(super::at(&path, err)),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "exhausted filename suffixes",
    ))
}
