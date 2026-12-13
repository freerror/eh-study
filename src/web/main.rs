//! JSON bridge between the loopback Bun server and the study library.
mod commands;
mod snapshot;

use std::io;

use eh_study::{
    StudyTarget,
    storage::{MarkdownStore, TargetStorage},
};
use serde::Deserialize;
use serde_json::{Value, json};

use commands::Action;
use snapshot::{Snapshot, revision};

type Reply = Result<Value, Failure>;

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Request {
    Library,
    Create {
        title: String,
        #[serde(default)]
        source: String,
    },
    Open {
        name: String,
    },
    Change {
        name: String,
        revision: String,
        action: Action,
    },
}

struct Failure(u16, String);

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self(
            500,
            format!("Could not read or save the study library: {error}"),
        )
    }
}

fn handle(store: &MarkdownStore, request: Request) -> Reply {
    match request {
        Request::Library => library(store),
        Request::Create { title, source } => create(store, title, source),
        Request::Open { name } => open(store, &name, None),
        Request::Change {
            name,
            revision,
            action,
        } => open(store, &name, Some((revision, action))),
    }
}

fn library(store: &MarkdownStore) -> Reply {
    let targets: Vec<_> = store
        .target_names()?
        .into_iter()
        .map(|name| {
            let title = store.target_title(&name).ok();
            json!({"name": name, "title": title})
        })
        .collect();
    Ok(json!({ "targets": targets }))
}

fn create(store: &MarkdownStore, title: String, source: String) -> Reply {
    let mut target = StudyTarget::new(title).map_err(|err| Failure(422, err.to_string()))?;
    target.set_source(source);
    let mut file = store.new_target(&target);
    file.save(&target)?;
    let name = file
        .directory()
        .and_then(|path| path.file_name())
        .and_then(|name| name.to_str())
        .ok_or_else(|| Failure(500, "Could not identify the new target.".into()))?;
    Ok(json!(Snapshot::new(name, &target)))
}

fn open(store: &MarkdownStore, name: &str, change: Option<(String, Action)>) -> Reply {
    if !store.target_names()?.iter().any(|listed| listed == name) {
        return Err(Failure(404, "Target not found in the library.".into()));
    }
    let (mut file, mut target) = store.open_target(name)?;
    if let Some((expected, action)) = change {
        if expected != revision(&target) {
            return Err(Failure(
                409,
                "This target changed elsewhere. Copy any unsaved text, then reload the page."
                    .into(),
            ));
        }
        action.apply(&mut target).map_err(|err| Failure(422, err))?;
        file.save(&target)?;
    }
    Ok(json!(Snapshot::new(name, &target)))
}

fn main() -> io::Result<()> {
    let request = serde_json::from_reader(io::stdin().lock())
        .map_err(|_| Failure(400, "Invalid study request.".into()));
    let result = request.and_then(|request| handle(&MarkdownStore::configured()?, request));
    let envelope = match result {
        Ok(data) => json!({ "status": 200, "data": data }),
        Err(Failure(status, error)) => json!({ "status": status, "data": { "error": error } }),
    };
    serde_json::to_writer(io::stdout().lock(), &envelope)?;
    Ok(())
}
