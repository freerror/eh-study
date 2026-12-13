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
            vec![branch(PRIVATE_ENTRY, vec![leaf(PRIVATE_CHILD)])],
        )
        .unwrap();
    target
}

fn assert_private(text: &str) {
    assert!(!text.contains(PRIVATE_ENTRY), "entry leaked: {text}");
    assert!(!text.contains(PRIVATE_CHILD), "nested entry leaked: {text}");
}

#[test]
fn recite_hides_entries_and_follows_the_wrapped_bullet_editor_and_scrolling() {
    let mut study = StudyScreen::new(reading_target());
    let mut terminal = Terminal::new(TestBackend::new(32, 13)).unwrap();
    let text = draw_study(&mut terminal, &mut study);
    assert!(text.contains(PRIVATE_ENTRY));
    assert!(text.contains(PRIVATE_CHILD));
    assert!(text.contains("s: start reciting"));
    assert!(study.key(ch('s')));
    let text = draw_study(&mut terminal, &mut study);
    assert_private(&text);
    assert!(text.contains("Q1 First question?"));
    assert!(text.contains("f: finish reciting") && text.contains("a: add bullet"));
    assert!(!study.key(ch('a')));
    type_study(&mut study, &format!("{} end", "界".repeat(204)));
    let text = draw_study(&mut terminal, &mut study);
    assert_private(&text);
    assert!(text.contains("end"), "{text}");
    assert!(text.contains("Enter: commit"));
    assert!(study.key(key(KeyCode::Enter)));
    study.key(key(KeyCode::Down));
    let text = draw_study(&mut terminal, &mut study);
    assert_private(&text);
    assert!(text.contains("Q2 Second question?"), "{text}");
    study.key(key(KeyCode::PageUp));
    assert!(draw_study(&mut terminal, &mut study).contains('界'));
    study.key(key(KeyCode::Up));
    study.key(key(KeyCode::Up));
    let text = draw_study(&mut terminal, &mut study);
    assert_private(&text);
    assert!(text.contains("Q1 First question?"));
}

#[test]
fn recall_bullets_insert_inline_after_subtrees_and_edit_in_place() {
    let mut study = StudyScreen::new(reading_target());
    assert!(study.key(ch('s')));
    let mut terminal = Terminal::new(TestBackend::new(72, 18)).unwrap();
    assert!(!study.key(ch('a')));
    assert!(!study.key(key(KeyCode::Enter)));
    assert!(
        study
            .notice
            .as_deref()
            .unwrap()
            .contains("must not be blank")
    );
    type_study(&mut study, "Parent");
    assert_in_order(
        &draw_study(&mut terminal, &mut study),
        &["Q1", "  - Parent", "Q2"],
    );
    assert!(study.key(key(KeyCode::Enter)));
    submit_study(&mut study, 'n', "Child");
    study.key(key(KeyCode::Up));
    assert!(!study.key(ch('a')));
    type_study(&mut study, "Sibling");
    assert_in_order(
        &draw_study(&mut terminal, &mut study),
        &["    - Child", "  - Sibling", "Q2"],
    );
    assert!(study.key(key(KeyCode::Enter)));
    assert_eq!(study.view.selected, 3);
    study.key(key(KeyCode::Up));
    study.key(key(KeyCode::Up));
    assert!(!study.key(ch('e')));
    type_study(&mut study, " changed");
    let text = draw_study(&mut terminal, &mut study);
    assert_private(&text);
    assert_in_order(&text, &["  - Parent changed", "    - Child", "  - Sibling"]);
    assert!(study.key(key(KeyCode::Enter)));
    let ids = study
        .target
        .questions()
        .iter()
        .map(|q| q.id)
        .collect::<Vec<_>>();
    let [first, second] = recalls(&study.target, 0, [ids[0], ids[1]]);
    assert_eq!(
        first,
        [
            branch("Parent changed", vec![leaf("Child")]),
            leaf("Sibling")
        ]
    );
    assert!(second.is_empty());
}

fn assert_in_order(text: &str, parts: &[&str]) {
    let mut rest = text;
    for part in parts {
        rest = rest
            .split_once(part)
            .unwrap_or_else(|| panic!("missing {part:?} in {rest}"))
            .1;
    }
}

#[test]
fn personal_insight_toggles_on_one_recall_bullet_and_survives_edits_and_review() {
    let mut study = StudyScreen::new(reading_target());
    let mut terminal = Terminal::new(TestBackend::new(90, 25)).unwrap();
    study.key(key(KeyCode::Down));
    assert!(!study.key(ch('p'))); // Reading bullets cannot be marked.
    assert!(study.key(ch('s')));
    assert!(!study.key(ch('p'))); // Neither can question prompts.
    assert!(draw_study(&mut terminal, &mut study).contains("p: insight"));
    submit_study(&mut study, 'a', PRIVATE_ENTRY);
    submit_study(&mut study, 'n', "My idea");
    assert!(study.key(ch('p')));
    assert!(draw_study(&mut terminal, &mut study).contains("[Personal insight] My idea"));
    assert!(study.key(ch('p')));
    assert!(!draw_study(&mut terminal, &mut study).contains("[Personal insight]"));
    assert!(study.key(ch('p')));
    submit_study(&mut study, 'e', " expanded");
    submit_study(&mut study, 'n', PRIVATE_CHILD);
    assert!(study.key(ch('f')));
    let text = draw_study(&mut terminal, &mut study);
    assert_eq!(text.matches("[Personal insight]").count(), 1);
    assert!(text.contains("[Personal insight] My idea expanded"));
    assert!(text.contains("High (100%)")); // The unmarked child still counts.
    assert!(!study.key(ch('p')));
}

#[test]
fn legacy_recall_can_take_a_child_without_reinterpreting_prose_or_losing_review() {
    let mut target = reading_target();
    let id = target.questions()[0].id;
    let prose = "first line\n- literal list marker";
    target.start_recite().unwrap();
    target.set_recall(id, prose).unwrap();
    target.end_recite().unwrap();
    let review = eh_study::Review {
        rating: Some(4.try_into().unwrap()),
        notes: "existing notes".into(),
    };
    target.set_review(id, review.clone()).unwrap();
    target.switch_mode(Phase::Reciting).unwrap();
    let mut study = StudyScreen::new(target);
    study.key(key(KeyCode::Down));
    assert!(study.key(ch('p')));
    let marked = study.target.sessions()[0].answer(id).unwrap();
    assert!(marked.recall_bullets()[0].insight);
    assert_eq!(marked.recall_bullets()[0].text, prose);
    assert_eq!(
        eh_study::outline::outline_similarity(
            &study.target.questions()[0].entry,
            marked.recall_bullets()
        ),
        None
    );
    assert!(study.key(ch('p')));
    submit_study(&mut study, 'n', "new child");
    let answer = study.target.sessions()[0].answer(id).unwrap();
    assert_eq!(
        answer.recall_bullets(),
        [branch(prose, vec![leaf("new child")])]
    );
    assert_eq!(answer.review, review);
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

fn type_recall(app: &mut App, command: char, answer: &str) {
    assert!(app.key(ch(command)));
    type_app(app, answer);
    assert!(app.key(key(KeyCode::Enter)));
}

fn draw_app(app: &mut App) -> String {
    let mut terminal = Terminal::new(TestBackend::new(72, 18)).unwrap();
    terminal.draw(|frame| app.render(frame)).unwrap();
    screen(&terminal)
}

fn recalls(target: &StudyTarget, index: usize, ids: [QuestionId; 2]) -> [&[EntryBullet]; 2] {
    ids.map(|id| {
        target.sessions()[index]
            .answer(id)
            .unwrap()
            .recall_bullets()
    })
}

fn leaf(text: &str) -> EntryBullet {
    branch(text, vec![])
}

fn branch(text: &str, children: Vec<EntryBullet>) -> EntryBullet {
    EntryBullet::new(text, children)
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

    let first = [branch("faq from memory", vec![leaf("second line")])];
    let second = [leaf("other answer")];
    let mut app = open_selected(app_at_picker(&store));
    app.key(ch('s'));
    type_recall(&mut app, 'a', "faq from memory");
    type_recall(&mut app, 'n', "second line");
    await_poll(&mut app, |_| {
        store.open_target(name).is_ok_and(|(_, saved)| {
            saved.phase() == Phase::Reciting && recalls(&saved, 0, ids) == [&first[..], &[]]
        })
    });
    app.key(key(KeyCode::Down));
    type_recall(&mut app, 'a', "other answer");
    assert!(!app.key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)));
    app.shutdown().unwrap();

    let mut restored = open_selected(app_at_picker(&store));
    let target = &restored.active.as_ref().unwrap().study.target;
    assert_eq!(target.phase(), Phase::Reciting);
    assert_eq!(recalls(target, 0, ids), [&first[..], &second[..]]);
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
    assert!(text.contains("Reviewing:") && text.contains("s: finish session"));
    restored.shutdown().unwrap();
    let target = store.open_target(name).unwrap().1;
    assert_eq!(target.phase(), Phase::Reviewing);
    assert_eq!(recalls(&target, 0, ids), [&first[..], &second[..]]);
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
    type_recall(&mut app, 'a', "A different recall");
    app.key(ch('f'));
    app.shutdown().unwrap();

    let name = directory.file_name().unwrap().to_str().unwrap();
    let loaded = store.open_target(name).unwrap().1;
    assert_eq!(loaded.sessions().len(), 2);
    assert_eq!(loaded.sessions()[0], target.sessions()[0]);
    assert_eq!(
        recalls(&loaded, 1, ids),
        [&[][..], &[leaf("A different recall")][..]]
    );
    assert_eq!(fs::read_to_string(first_session).unwrap(), first_before);
    assert_eq!(fs::read_dir(directory).unwrap().count(), 3);
}
