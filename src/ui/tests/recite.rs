use std::path::{Path, PathBuf};

use eh_study::{QuestionId, storage::TargetStorage};

use super::*;

const PRIVATE_ENTRY: &str = "EntrySecret";
const PRIVATE_CHILD: &str = "ChildSecret";

fn reading_target() -> StudyTarget {
    let mut target = StudyTarget::new("Circuits").unwrap();
    let first = target.add_question("First question?").unwrap();
    target.add_question("Second question?").unwrap();
    target.begin_reading().unwrap();
    target
        .set_entry(
            first,
            vec![EntryBullet {
                text: PRIVATE_ENTRY.into(),
                children: vec![EntryBullet {
                    text: PRIVATE_CHILD.into(),
                    children: vec![],
                }],
            }],
        )
        .unwrap();
    target
}

fn assert_private(text: &str) {
    assert!(!text.contains(PRIVATE_ENTRY), "entry leaked: {text}");
    assert!(!text.contains(PRIVATE_CHILD), "nested entry leaked: {text}");
}

#[test]
fn recite_hides_entries_and_follows_the_multiline_editor_and_scrolling() {
    let mut study = StudyScreen::new(reading_target());
    let mut terminal = Terminal::new(TestBackend::new(32, 13)).unwrap();
    let text = draw_study(&mut terminal, &mut study);
    assert!(text.contains(PRIVATE_ENTRY));
    assert!(text.contains(PRIVATE_CHILD));
    assert!(text.contains("s: start reciting"));
    assert!(study.key(ch('s')));
    let text = draw_study(&mut terminal, &mut study);
    assert_private(&text);
    assert!(text.contains("Q1 First question?") && text.contains("Recall:"));
    assert!(text.contains("f: finish reciting"));
    assert!(!study.key(key(KeyCode::Enter)));
    for _ in 0..12 {
        assert!(study.key(ch('界')));
        assert!(study.key(key(KeyCode::Enter)));
    }
    for c in "last line".chars() {
        assert!(study.key(ch(c)));
    }
    let text = draw_study(&mut terminal, &mut study);
    assert_private(&text);
    assert!(text.contains("last line"));
    assert!(text.contains("Enter: new line"));
    assert!(!study.key(key(KeyCode::Home)));
    assert!(!study.key(key(KeyCode::Up)));
    assert!(study.key(ch('x')));
    let id = study.target.questions()[0].id;
    assert!(
        study.target.sessions()[0]
            .answer(id)
            .unwrap()
            .recall
            .ends_with("x界\nlast line")
    );

    study.key(key(KeyCode::Esc));
    study.key(key(KeyCode::PageDown));
    let text = draw_study(&mut terminal, &mut study);
    assert_private(&text);
    assert!(text.contains("Q2 Second question?"));
    study.key(key(KeyCode::Up));
    let text = draw_study(&mut terminal, &mut study);
    assert_private(&text);
    assert!(text.contains("Q1 First question?"));
}

fn path_with(directory: &Path, description: &str) -> PathBuf {
    fs::read_dir(directory)
        .unwrap()
        .map(|file| file.unwrap().path())
        .find(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .contains(description)
        })
        .unwrap()
}

fn use_crlf(path: &Path) -> String {
    let text = fs::read_to_string(path).unwrap().replace('\n', "\r\n");
    fs::write(path, &text).unwrap();
    text
}

fn type_recall(app: &mut App, answer: &str) {
    assert!(app.key(key(KeyCode::Enter)));
    for c in answer.chars() {
        assert!(app.key(if c == '\n' {
            key(KeyCode::Enter)
        } else {
            ch(c)
        }));
    }
}

fn draw_app(app: &mut App) -> String {
    let mut terminal = Terminal::new(TestBackend::new(72, 18)).unwrap();
    terminal.draw(|frame| app.render(frame)).unwrap();
    screen(&terminal)
}

fn recalls(target: &StudyTarget, index: usize, ids: [QuestionId; 2]) -> [&str; 2] {
    ids.map(|id| target.sessions()[index].answer(id).unwrap().recall.as_str())
}

#[test]
fn recall_edits_restore_by_question_and_finish_persists_reviewing() {
    let temp = tempfile::tempdir().unwrap();
    let store = MarkdownStore::new(temp.path());
    let target = reading_target();
    let ids = [target.questions()[0].id, target.questions()[1].id];
    let mut stored = store.new_target(&target);
    stored.save(&target).unwrap();
    let directory = stored.directory().unwrap().to_owned();
    let name = directory.file_name().unwrap().to_str().unwrap();
    let entry = path_with(&directory, "_Questions_Entry_");
    let entry_before = use_crlf(&entry);
    drop(stored);

    let first_answer = "faq from memory\nsecond line";
    let mut app = open_selected(app_at_picker(&store));
    app.key(ch('s'));
    type_recall(&mut app, first_answer);
    assert!(app.key(key(KeyCode::Esc)));
    await_poll(&mut app, |_| {
        store.open_target(name).is_ok_and(|(_, saved)| {
            saved.phase() == Phase::Reciting && recalls(&saved, 0, ids) == [first_answer, ""]
        })
    });
    app.key(key(KeyCode::Down));
    type_recall(&mut app, "other answer");
    assert!(!app.key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)));
    app.shutdown().unwrap();

    let mut restored = open_selected(app_at_picker(&store));
    let target = &restored.active.as_ref().unwrap().study.target;
    assert_eq!(target.phase(), Phase::Reciting);
    assert_eq!(recalls(target, 0, ids), [first_answer, "other answer"]);
    let text = draw_app(&mut restored);
    assert_private(&text);
    for expected in [
        "Reciting:",
        "faq from memory",
        "second line",
        "other answer",
    ] {
        assert!(text.contains(expected), "{expected:?} missing from {text}");
    }
    restored.key(ch('f'));
    let text = draw_app(&mut restored);
    assert!(text.contains("Reviewing:") && text.contains("s: recite again"));
    restored.shutdown().unwrap();
    let target = store.open_target(name).unwrap().1;
    assert_eq!(target.phase(), Phase::Reviewing);
    assert_eq!(recalls(&target, 0, ids), [first_answer, "other answer"]);
    assert_eq!(fs::read_to_string(entry).unwrap(), entry_before);
}

#[test]
fn another_recite_starts_blank_and_does_not_rewrite_the_previous_session() {
    let temp = tempfile::tempdir().unwrap();
    let store = MarkdownStore::new(temp.path());
    let mut target = reading_target();
    let ids = [target.questions()[0].id, target.questions()[1].id];
    target.start_recite().unwrap();
    target.set_recall(ids[0], "PreviousRecall").unwrap();
    target.end_recite().unwrap();
    let mut stored = store.new_target(&target);
    stored.save(&target).unwrap();
    let directory = stored.directory().unwrap().to_owned();
    let first_session = path_with(&directory, "_Questions_Recite_");
    let first_before = use_crlf(&first_session);
    drop(stored);

    let mut app = open_selected(app_at_picker(&store));
    app.key(ch('s'));
    let text = draw_app(&mut app);
    assert_private(&text);
    assert!(text.contains("Session 2"));
    assert!(!text.contains("PreviousRecall"));
    app.key(key(KeyCode::Down));
    type_recall(&mut app, "A different recall");
    app.key(key(KeyCode::Esc));
    app.key(ch('f'));
    app.shutdown().unwrap();

    let name = directory.file_name().unwrap().to_str().unwrap();
    let loaded = store.open_target(name).unwrap().1;
    assert_eq!(loaded.sessions().len(), 2);
    assert_eq!(loaded.sessions()[0], target.sessions()[0]);
    assert_eq!(recalls(&loaded, 1, ids), ["", "A different recall"]);
    assert_eq!(fs::read_to_string(first_session).unwrap(), first_before);
    assert_eq!(fs::read_dir(directory).unwrap().count(), 3);
}
