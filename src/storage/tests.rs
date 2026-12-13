use std::{
    thread::{self, ThreadId},
    time::{Duration, Instant},
};

use chrono::TimeZone;

use super::*;
use crate::{EntryBullet, Rating, Review};

mod modes;

fn minute(hour: u32, minute: u32) -> Minute {
    let time = chrono::Utc
        .with_ymd_and_hms(2026, 11, 30, hour, minute, 53)
        .unwrap();
    Minute::from(SystemTime::from(time))
}

impl StoredTarget {
    fn save_at(&mut self, target: &StudyTarget, now: Minute) -> io::Result<()> {
        self.save_with_clock(target, || now.clone())
    }
}

fn basename(stored: &StoredTarget) -> &str {
    stored
        .directory()
        .unwrap()
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
}

#[test]
fn local_storage_resolves_relative_to_config_and_accepts_absolute_paths() {
    let temp = tempfile::tempdir().unwrap();
    let config = temp.path().join("eh-study.json");
    let absolute = temp.path().join("elsewhere");
    for dir in [Path::new("data"), &absolute] {
        let settings = serde_json::json!({"data_dir": dir, "use_native_storage": false});
        fs::write(&config, settings.to_string()).unwrap();
        let store = MarkdownStore::from_config(&config).unwrap();
        assert_eq!(store.root(), temp.path().join(dir));
        let target = StudyTarget::new("Local notes").unwrap();
        store.new_target(&target).save(&target).unwrap();
        assert_eq!(store.target_names().unwrap().len(), 1);
    }
}

#[test]
fn missing_or_invalid_storage_config_reports_the_file_instead_of_switching_libraries() {
    let temp = tempfile::tempdir().unwrap();
    let config = temp.path().join("eh-study.json");
    let err = MarkdownStore::from_config(&config).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::NotFound);
    for text in [
        "not JSON",
        r#"{"data_dir":"data","use_native_storage":"false"}"#,
        r#"{"data_dir":" ","use_native_storage":false}"#,
    ] {
        fs::write(&config, text).unwrap();
        let err = MarkdownStore::from_config(&config).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        assert!(err.to_string().contains("eh-study.json"));
    }
}

#[test]
fn independent_creation_and_first_save_names_stay_stable_after_reopen() {
    let temp = tempfile::tempdir().unwrap();
    let store = MarkdownStore::new(temp.path());
    let mut target = StudyTarget::new("How plants make food").unwrap();
    let mut stored = store.new_at(&target, minute(16, 22));
    assert_eq!(stored.directory(), None);
    assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 0);

    stored.save_at(&target, minute(16, 25)).unwrap();
    assert_eq!(basename(&stored), "20261130T1622_How_plants_make_food");
    let entry = stored
        .directory()
        .unwrap()
        .join("20261130T1625_Questions_Entry_How_plants_make_food.md");
    assert!(entry.is_file());

    let (mut reopened, loaded) = store.open_target(basename(&stored)).unwrap();
    assert_eq!(target, loaded);
    target.add_question("Why?").unwrap();
    reopened.save_at(&target, minute(16, 29)).unwrap();
    assert_eq!(
        fs::read_dir(reopened.directory().unwrap()).unwrap().count(),
        1
    );
    assert!(fs::read_to_string(entry).unwrap().contains("## Why?"));
    assert_eq!(store.open_target(basename(&reopened)).unwrap().1, target);
}

#[test]
fn same_minute_targets_do_not_share_a_directory() {
    let temp = tempfile::tempdir().unwrap();
    let store = MarkdownStore::new(temp.path());
    let mut first = StudyTarget::new("Title with / and ..").unwrap();
    let mut second = first.clone();
    first.add_question("First target").unwrap();
    second.add_question("Second target").unwrap();
    let mut one = store.new_at(&first, minute(16, 22));
    let mut two = store.new_at(&second, minute(16, 22));
    one.save_at(&first, minute(16, 22)).unwrap();
    two.save_at(&second, minute(16, 22)).unwrap();

    assert_eq!(basename(&one), "20261130T1622_Title_with_and");
    assert_eq!(basename(&two), "20261130T1622_Title_with_and-2");
    assert_eq!(store.open_target(basename(&one)).unwrap().1, first);
    assert_eq!(store.open_target(basename(&two)).unwrap().1, second);
}

#[test]
fn catalog_lists_only_target_directories_by_newest_timestamp() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("targets");
    let store = MarkdownStore::new(&root);
    assert!(store.target_names().unwrap().is_empty());

    fs::create_dir_all(root.join("20261130T1622_Older")).unwrap();
    fs::create_dir(root.join("20261130T1623_Newer-2")).unwrap();
    fs::create_dir(root.join("not-a-target")).unwrap();
    fs::write(root.join("20261130T1624_Not_a_directory"), "").unwrap();
    assert_eq!(
        store.target_names().unwrap(),
        ["20261130T1623_Newer-2", "20261130T1622_Older"]
    );
}

fn bullet(text: &str, children: Vec<EntryBullet>) -> EntryBullet {
    EntryBullet::new(text, children)
}

#[test]
fn insight_marker_is_distinct_from_literal_markdown_and_survives_new_sessions() {
    let temp = tempfile::tempdir().unwrap();
    let store = MarkdownStore::new(temp.path());
    let mut target = StudyTarget::new("Topic").unwrap();
    let id = target.add_question("Why?").unwrap();
    target.begin_reading().unwrap();
    let literal = bullet("**Personal insight:** ordinary text", vec![]);
    target.set_entry(id, vec![literal.clone()]).unwrap();
    target.start_recite().unwrap();
    let mut insight = bullet("My idea\nwith \\ and 界", vec![bullet("Detail", vec![])]);
    insight.insight = true;
    target
        .set_recall_outline(id, vec![literal, insight])
        .unwrap();
    let mut stored = store.new_target(&target);
    stored.save(&target).unwrap();
    let session = fs::read_to_string(&stored.sessions[0]).unwrap();
    assert!(
        session.contains("- **Personal insight:** ordinary text\n* **Personal insight:** My idea")
    );
    assert_eq!(store.open_target(basename(&stored)).unwrap().1, target);
    target.end_recite().unwrap();
    target.start_recite().unwrap();
    stored.save(&target).unwrap();
    let reopened = store.open_target(basename(&stored)).unwrap().1;
    assert_eq!(reopened, target);
    let next = reopened.sessions()[1].answer(id).unwrap();
    assert!(next.recall_bullets().is_empty());
}

#[test]
fn source_notes_are_optional_and_never_become_questions_or_recall_content() {
    let legacy = "# Topic\n\nStudy phase: Survey\n\n## A question\n\n";
    let (mut target, _) = decode_entry(legacy).unwrap();
    assert_eq!(target.source(), "");
    assert_eq!(encode_entry(&target, false), legacy);
    let source = "## A book\n\n- [Chapter](https://example.org)\n> quote\nDeleted question ID: 1\n\\path 界\n";
    target.set_source(source);
    target.begin_reading().unwrap();
    target.start_recite().unwrap();
    let session = encode_session(&target, 0);
    assert!(!session.contains("A book"));
    target.switch_mode(Phase::Reading).unwrap();
    let entry = encode_entry(&target, true);
    assert!(entry.contains("Source notes:\n\n> ## A book\n> \n> - [Chapter]"));
    let (mut reopened, paused) = decode_entry(&entry).unwrap();
    assert!(paused);
    assert_eq!(reopened.source(), source);
    assert_eq!(reopened.questions(), target.questions());
    reopened.set_source("");
    assert!(!encode_entry(&reopened, true).contains("Source notes:"));
}

#[test]
fn markdown_round_trip_preserves_nested_entries_and_two_sessions() {
    let temp = tempfile::tempdir().unwrap();
    let store = MarkdownStore::new(temp.path());
    let mut target = StudyTarget::new("Proxy # 雪\nA title").unwrap();
    let mut stored = store.new_at(&target, minute(16, 22));
    let prompt = "Why?\r\n## A literal heading \\n";
    let id = target.add_question(prompt).unwrap();
    let blank = target.add_question(prompt).unwrap();
    target.begin_reading().unwrap();
    target
        .set_entry(
            id,
            vec![
                bullet(
                    "Parent",
                    vec![
                        bullet("Child", vec![bullet("  - Literal\nline  ", vec![])]),
                        bullet("Sibling", vec![]),
                    ],
                ),
                bullet("", vec![]),
            ],
        )
        .unwrap();
    stored.save_at(&target, minute(16, 25)).unwrap();
    let entry = fs::read_to_string(stored.entry.as_ref().unwrap()).unwrap();
    assert!(entry.contains("- Parent\n  - Child\n    - "));
    assert_eq!(store.open_target(basename(&stored)).unwrap().1, target);

    target.start_recite().unwrap();
    target
        .set_recall(id, "First recall\r\n\n## Literal\n> quote\n")
        .unwrap();
    target.set_recall(blank, "   ").unwrap();
    target.end_recite().unwrap();
    target
        .set_review(
            id,
            Review {
                rating: Some(Rating::try_from(5).unwrap()),
                notes: "Revisit \\r\nRating: 1\n".into(),
            },
        )
        .unwrap();
    stored.save_at(&target, minute(17, 22)).unwrap();
    let first_path = stored.sessions[0].clone();
    let first_bytes = fs::read(&first_path).unwrap();
    assert_eq!(
        first_path.file_name().unwrap(),
        "20261130T1722_Questions_Recite_Proxy_雪_A_title.md"
    );

    let (mut reopened, mut loaded) = store.open_target(basename(&stored)).unwrap();
    assert_eq!(loaded, target);
    loaded.start_recite().unwrap();
    loaded.set_recall(id, "Second recall").unwrap();
    reopened.save_at(&loaded, minute(17, 22)).unwrap();
    let second_path = reopened.sessions[1].clone();
    assert_eq!(
        second_path.file_name().unwrap(),
        "20261130T1722_Questions_Recite_Proxy_雪_A_title-2.md"
    );

    let (mut reopened, mut reciting) = store.open_target(basename(&reopened)).unwrap();
    assert_eq!(reciting, loaded);
    reciting.end_recite().unwrap();
    reciting
        .set_review(
            id,
            Review {
                rating: None,
                notes: "Not rated yet".into(),
            },
        )
        .unwrap();
    reopened.save_at(&reciting, minute(17, 45)).unwrap();
    assert_eq!(reopened.sessions, [first_path.clone(), second_path]);
    assert_eq!(fs::read(first_path).unwrap(), first_bytes);
    assert_eq!(
        fs::read_dir(reopened.directory().unwrap()).unwrap().count(),
        3
    );
    assert_eq!(store.open_target(basename(&reopened)).unwrap().1, reciting);
}

#[test]
fn sessions_first_saved_in_one_batch_have_independent_timestamps_and_keep_order() {
    let temp = tempfile::tempdir().unwrap();
    let store = MarkdownStore::new(temp.path());
    let mut target = StudyTarget::new("Clock").unwrap();
    let id = target.add_question("Time?").unwrap();
    target.begin_reading().unwrap();
    let mut stored = store.new_at(&target, minute(16, 22));
    for answer in ["First", "Second"] {
        target.start_recite().unwrap();
        target.set_recall(id, answer).unwrap();
        target.end_recite().unwrap();
    }
    let mut times = [minute(17, 9), minute(17, 10), minute(17, 8)].into_iter();
    stored
        .save_with_clock(&target, || times.next().unwrap())
        .unwrap();
    assert_eq!(
        stored.sessions[0].file_name().unwrap(),
        "20261130T1710_Questions_Recite_Clock.md"
    );
    assert_eq!(
        stored.sessions[1].file_name().unwrap(),
        "20261130T1708_Questions_Recite_Clock.md"
    );
    assert_eq!(store.open_target(basename(&stored)).unwrap().1, target);
}

struct TracedStorage {
    inner: StoredTarget,
    writes: Vec<ThreadId>,
}

impl TargetStorage for TracedStorage {
    fn save(&mut self, snapshot: &StudyTarget) -> io::Result<()> {
        self.writes.push(thread::current().id());
        self.inner.save(snapshot)
    }
}

#[test]
fn edits_coalesce_and_shutdown_flushes_latest_snapshot_on_worker() {
    let temp = tempfile::tempdir().unwrap();
    let store = MarkdownStore::new(temp.path());
    let mut target = StudyTarget::new("Debounce").unwrap();
    let backend = TracedStorage {
        inner: store.new_target(&target),
        writes: vec![],
    };
    let autosave = Autosave::start(backend, Duration::from_secs(3600)).unwrap();
    autosave.schedule(&target).unwrap();
    target.add_question("First edit").unwrap();
    autosave.schedule(&target).unwrap();
    target.add_question("Latest edit").unwrap();
    autosave.schedule(&target).unwrap();
    assert_eq!(fs::read_dir(store.root()).unwrap().count(), 0);

    let backend = autosave.shutdown().unwrap();
    assert_eq!(backend.writes.len(), 1);
    assert_ne!(backend.writes[0], thread::current().id());
    assert_eq!(
        store.open_target(basename(&backend.inner)).unwrap().1,
        target
    );
}

fn wait_for_result<S: TargetStorage + Send + 'static>(autosave: &Autosave<S>) -> io::Result<()> {
    let start = Instant::now();
    loop {
        if let Some(result) = autosave.try_result() {
            return result;
        }
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "no autosave result"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn autosave_runs_after_quiet_period_without_needing_shutdown() {
    let temp = tempfile::tempdir().unwrap();
    let store = MarkdownStore::new(temp.path());
    let target = StudyTarget::new("Quiet period").unwrap();
    let autosave = Autosave::start(store.new_target(&target), Duration::from_millis(25)).unwrap();
    let start = Instant::now();
    autosave.schedule(&target).unwrap();
    wait_for_result(&autosave).unwrap();
    assert!(start.elapsed() >= Duration::from_millis(25));
    let directory = fs::read_dir(temp.path())
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .file_name();
    assert_eq!(
        store.open_target(directory.to_str().unwrap()).unwrap().1,
        target
    );
    autosave.shutdown().unwrap();
}

#[test]
fn autosave_reports_failure_and_retries_pending_snapshot_on_shutdown() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("not-a-directory");
    fs::write(&root, "do not overwrite").unwrap();
    let store = MarkdownStore::new(&root);
    let target = StudyTarget::new("Retry").unwrap();
    let autosave = Autosave::start(store.new_target(&target), Duration::ZERO).unwrap();
    autosave.schedule(&target).unwrap();
    let err = wait_for_result(&autosave).unwrap_err();
    assert!(err.to_string().contains(&root.display().to_string()));
    assert_eq!(fs::read_to_string(&root).unwrap(), "do not overwrite");
    assert!(autosave.try_result().is_none());

    fs::remove_file(&root).unwrap();
    let stored = autosave.shutdown().unwrap();
    assert_eq!(store.open_target(basename(&stored)).unwrap().1, target);

    let blocked = temp.path().join("blocked");
    fs::write(&blocked, "still a file").unwrap();
    let autosave = Autosave::start(
        MarkdownStore::new(&blocked).new_target(&target),
        Duration::from_secs(3600),
    )
    .unwrap();
    autosave.schedule(&target).unwrap();
    let err = autosave.shutdown().unwrap_err();
    assert!(err.to_string().contains(&blocked.display().to_string()));
}

#[test]
fn reopening_invalid_markdown_reports_file_and_refuses_invalid_target_names() {
    let temp = tempfile::tempdir().unwrap();
    let store = MarkdownStore::new(temp.path());
    let target = StudyTarget::new("Invalid file").unwrap();
    let mut stored = store.new_at(&target, minute(16, 22));
    stored.save_at(&target, minute(16, 22)).unwrap();
    let path = stored.entry.as_ref().unwrap();
    fs::write(
        path,
        "# Invalid file\nStudy phase: Reading\n## Why?\n  - Missing parent\n",
    )
    .unwrap();
    let err = store.open_target(basename(&stored)).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    assert!(err.to_string().contains(&path.display().to_string()));
    assert_eq!(
        store
            .open_target("../20261130T1622_Invalid_file")
            .unwrap_err()
            .kind(),
        io::ErrorKind::InvalidInput
    );
}
