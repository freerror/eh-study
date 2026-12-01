use eh_study::{Rating, Review, storage::TargetStorage};

use super::*;

#[test]
fn survey_edits_existing_prompt_in_place() {
    let mut study = StudyScreen::new(StudyTarget::new("Topic").unwrap());
    assert!(!study.key(ch('e')));
    assert!(study.draft.is_none());
    for prompt in ["First", "Middle", "Last"] {
        submit_study(&mut study, 'a', prompt);
    }
    let original = study.target.questions().to_vec();
    study.key(key(KeyCode::Up));

    let mut terminal = Terminal::new(TestBackend::new(48, 18)).unwrap();
    assert!(draw_study(&mut terminal, &mut study).contains("e: edit question"));
    assert!(!study.key(ch('e')));
    assert_eq!(study.draft.as_ref().unwrap().text, "Middle");
    type_study(&mut study, " revised");
    let preview = draw_study(&mut terminal, &mut study);
    let rows: Vec<_> = preview.lines().collect();
    let row = rows
        .iter()
        .position(|line| line.contains("Q2 Middle revised"))
        .unwrap();
    assert!(rows[row - 1].contains("Q1 First"));
    assert!(rows[row + 1].contains("Q3 Last"));
    assert_eq!(study.target.questions(), original);

    assert!(study.key(key(KeyCode::Enter)));
    assert_eq!(study.view.selected, 1);
    let mut expected = original;
    expected[1].prompt = "Middle revised".into();
    assert_eq!(study.target.questions(), expected);
}

#[test]
fn survey_rejects_blank_prompt_and_esc_discards_the_edit() {
    let mut study = StudyScreen::new(StudyTarget::new("Topic").unwrap());
    submit_study(&mut study, 'a', "Original");
    let original = study.target.clone();
    study.key(ch('e'));
    for _ in "Original".chars() {
        study.key(key(KeyCode::Backspace));
    }
    type_study(&mut study, "   ");
    assert!(!study.key(key(KeyCode::Enter)));
    let mut terminal = Terminal::new(TestBackend::new(48, 18)).unwrap();
    assert!(draw_study(&mut terminal, &mut study).contains("question prompt must not be blank"));
    assert_eq!(study.draft.as_ref().unwrap().text, "   ");
    assert_eq!(study.target, original);

    type_study(&mut study, "Never saved");
    assert!(!study.key(key(KeyCode::Esc)));
    assert!(study.draft.is_none());
    assert!(study.notice.is_none());
    assert_eq!(study.target, original);
}

#[test]
fn edited_reviewed_prompt_reopens_without_rewriting_recites() {
    let dir = tempfile::tempdir().unwrap();
    let store = MarkdownStore::new(dir.path());
    let target = reviewed_target();
    let mut stored = store.new_target(&target);
    stored.save(&target).unwrap();
    let directory = stored.directory().unwrap();
    let name = directory.file_name().unwrap().to_str().unwrap();
    let recites: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .contains("_Recite_")
        })
        .map(|path| {
            let bytes = fs::read(&path).unwrap();
            assert!(String::from_utf8_lossy(&bytes).contains("## Question 3: Old prompt: \\\\"));
            (path, bytes)
        })
        .collect();
    assert_eq!(recites.len(), 2);

    let mut app = open_selected(app_at_picker(&store));
    for input in [key(KeyCode::Tab), ch('1'), key(KeyCode::Down), ch('e')] {
        assert!(app.key(input));
    }
    type_app(&mut app, " revised");
    assert!(app.key(key(KeyCode::Enter)));
    assert!(!app.key(ch('q')));
    app.shutdown().unwrap();

    let (_, reopened) = store.open_target(name).unwrap();
    let mut expected = target.questions().to_vec();
    expected[1].prompt.push_str(" revised");
    assert_eq!(reopened.phase(), Phase::Survey);
    assert_eq!(reopened.questions(), expected);
    assert_eq!(reopened.sessions(), target.sessions());
    for (path, bytes) in recites {
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
}

fn reviewed_target() -> StudyTarget {
    let mut target = StudyTarget::new("Topic").unwrap();
    let first = target.add_question("First").unwrap();
    target.add_question("Last").unwrap();
    let edited = target
        .insert_question_after(Some(first), "Old prompt: \\")
        .unwrap();
    target.begin_reading().unwrap();
    target
        .set_entry(
            edited,
            vec![EntryBullet {
                text: "Answer bullet".into(),
                children: vec![EntryBullet {
                    text: "Detail".into(),
                    children: vec![],
                }],
            }],
        )
        .unwrap();
    for (recall, rating, notes) in [
        ("Earlier recall", 2, "Earlier notes"),
        ("Latest recall", 4, "Latest notes"),
    ] {
        target.start_recite().unwrap();
        target.set_recall(edited, recall).unwrap();
        target.end_recite().unwrap();
        target
            .set_review(
                edited,
                Review {
                    rating: Some(Rating::try_from(rating).unwrap()),
                    notes: notes.into(),
                },
            )
            .unwrap();
    }
    target
}
