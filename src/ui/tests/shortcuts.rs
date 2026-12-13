use eh_study::storage::TargetStorage;

use super::*;

#[test]
fn mode_and_selection_shortcuts_only_apply_outside_editors() {
    let mut study = StudyScreen::new(StudyTarget::new("Topic").unwrap());
    assert!(!study.key(ch('l'))); // Cannot leave an empty Survey.
    study.key(ch('a'));
    assert!(!study.key(key(KeyCode::Esc))); // Blank draft stays open.
    type_study(&mut study, "dhjkl");
    study.key(key(KeyCode::Left));
    study.key(ch('X'));
    assert!(study.key(key(KeyCode::Esc)));
    assert_eq!(study.target.questions()[0].prompt, "dhjkXl");
    submit_study(&mut study, 'a', "Second");
    study.key(ch('k'));
    assert_eq!(study.view.selected, 0);
    study.key(ch('j'));
    assert_eq!(study.view.selected, 1);
    assert!(!study.key(ch('h')));
    assert!(study.key(key(KeyCode::Right)));
    assert_eq!(study.target.phase(), Phase::Reading);
    assert!(study.key(ch('l')));
    assert_eq!(study.target.phase(), Phase::Reciting);
    assert!(study.key(ch('l')));
    assert_eq!(study.target.phase(), Phase::Reviewing);
    assert!(!study.key(ch('l')));
    assert!(study.key(ch('4')));
    assert!(study.key(key(KeyCode::Left)));
    assert!(study.key(ch('h')));
    assert!(study.key(ch('h')));
    assert_eq!(study.target.phase(), Phase::Survey);
    assert_eq!(study.target.sessions().len(), 1);
}

#[test]
fn deleting_bullets_removes_only_the_selected_subtree() {
    let mut study = StudyScreen::new(StudyTarget::new("Topic").unwrap());
    submit_study(&mut study, 'a', "Prompt");
    study.key(ch('l'));
    for phase in [Phase::Reading, Phase::Reciting] {
        assert_eq!(study.target.phase(), phase);
        assert!(!study.key(ch('d'))); // Question heading is not a bullet.
        submit_study(&mut study, 'a', "Parent");
        submit_study(&mut study, 'n', "Child");
        study.key(ch('k'));
        submit_study(&mut study, 'a', "Sibling");
        study.key(ch('k'));
        study.key(ch('k'));
        assert!(study.key(ch('d')));
        let question = &study.target.questions()[0];
        let bullets = if phase == Phase::Reading {
            question.entry.as_slice()
        } else {
            study.target.sessions()[0]
                .answer(question.id)
                .unwrap()
                .recall_bullets()
        };
        assert_eq!(bullets.len(), 1);
        assert_eq!(bullets[0].text, "Sibling");
        assert_eq!(study.view.selected, 1);
        study.key(ch('l'));
    }
}

#[test]
fn escape_and_ctrl_s_save_through_the_app_and_reopen() {
    let temp = tempfile::tempdir().unwrap();
    let store = MarkdownStore::new(temp.path());
    let mut app = app_at_picker(&store);
    app.key(ch('n'));
    type_app(&mut app, "Topic");
    app.key(key(KeyCode::Esc));
    app.key(ctrl('s')); // Skip optional source notes.
    app.key(ch('a'));
    type_app(&mut app, "Prompt");
    app.key(ctrl('s'));
    app.key(ch('l'));
    app.key(ch('a'));
    type_app(&mut app, "Entry");
    app.key(key(KeyCode::Esc));
    app.key(ch('l'));
    app.key(ch('a'));
    type_app(&mut app, "Recall");
    app.key(ctrl('s'));
    app.key(ch('l'));
    app.key(ch('n'));
    type_app(&mut app, "First line");
    app.key(key(KeyCode::Enter));
    type_app(&mut app, "Second line");
    app.key(ctrl('s'));
    assert!(!app.active.as_ref().unwrap().study.is_editing());
    app.shutdown().unwrap();

    let app = open_selected(app_at_picker(&store));
    let target = &app.active.as_ref().unwrap().study.target;
    let question = &target.questions()[0];
    assert_eq!(question.prompt, "Prompt");
    assert_eq!(question.entry[0].text, "Entry");
    let answer = target.sessions()[0].answer(question.id).unwrap();
    assert_eq!(answer.recall_bullets()[0].text, "Recall");
    assert_eq!(answer.review.notes, "First line\nSecond line");
    app.shutdown().unwrap();
}

#[test]
fn deleting_the_only_reviewed_question_does_not_reuse_its_id() {
    let temp = tempfile::tempdir().unwrap();
    let store = MarkdownStore::new(temp.path());
    let mut target = StudyTarget::new("Topic").unwrap();
    let retired = target.add_question("Retire me").unwrap();
    target.switch_mode(Phase::Reciting).unwrap();
    target.set_recall(retired, "Old recall").unwrap();
    target.switch_mode(Phase::Reviewing).unwrap();
    let mut storage = store.new_target(&target);
    storage.save(&target).unwrap();
    let directory = storage.directory().unwrap().to_owned();
    let name = directory.file_name().unwrap().to_str().unwrap();
    let recite = fs::read_dir(&directory)
        .unwrap()
        .map(|item| item.unwrap().path())
        .find(|path| path.to_string_lossy().contains("_Recite_"))
        .unwrap();
    let before = fs::read(&recite).unwrap();

    let mut study = StudyScreen::new(target);
    for _ in 0..3 {
        assert!(study.key(ch('h')));
    }
    assert!(study.key(ch('d')));
    assert_eq!(study.view.selected, 0);
    storage.save(&study.target).unwrap();
    let (mut storage, mut target) = store.open_target(name).unwrap();
    assert_eq!(target, study.target);
    let replacement = target.add_question("Replacement").unwrap();
    assert_ne!(replacement, retired);
    target.switch_mode(Phase::Reviewing).unwrap();
    storage.save(&target).unwrap();
    assert_eq!(store.open_target(name).unwrap().1, target);
    assert_eq!(target.sessions().len(), 2);
    assert!(target.sessions()[0].answers().is_empty());
    assert!(target.sessions()[1].answer(replacement).is_some());
    assert_eq!(fs::read(recite).unwrap(), before);
}
