use super::*;

fn submit(app: &mut App, command: char, text: &str) {
    assert!(app.key(ch(command)));
    type_app(app, text);
    assert!(app.key(key(KeyCode::Enter)));
}

fn back(app: &mut App) {
    assert!(app.key(key(KeyCode::Esc)));
    assert!(app.active.as_ref().unwrap().returning.is_some());
    await_poll(app, |app| app.active.is_none() && app.picker.job.is_none());
}

#[test]
fn new_target_prompts_for_source_and_every_mode_can_reference_it() {
    let temp = tempfile::tempdir().unwrap();
    let store = MarkdownStore::new(temp.path());
    let mut app = app_at_picker(&store);
    let mut terminal = Terminal::new(TestBackend::new(64, 14)).unwrap();
    submit(&mut app, 'n', "Physics");
    terminal.draw(|frame| app.render(frame)).unwrap();
    assert!(screen(&terminal).contains("Source notes (optional)"));
    type_app(&mut app, "## Book");
    app.key(key(KeyCode::Enter));
    type_app(&mut app, "- Ch. 1: q and i");
    app.key(ctrl('s'));
    submit(&mut app, 'a', "What flows?");
    back(&mut app);

    let mut app = open_selected(app);
    for phase in [
        Phase::Survey,
        Phase::Reading,
        Phase::Reciting,
        Phase::Reviewing,
    ] {
        terminal.draw(|frame| app.render(frame)).unwrap();
        let text = screen(&terminal);
        assert!(text.contains("i: source"), "{text}");
        assert!(!text.contains("## Book"));
        let before = app.active.as_ref().unwrap().study.target.clone();
        assert_eq!(before.phase(), phase);
        app.key(ch('i'));
        terminal.draw(|frame| app.render(frame)).unwrap();
        let text = screen(&terminal);
        assert!(text.contains("## Book") && text.contains("- Ch. 1: q and i"));
        assert!(!text.contains("What flows?"));
        app.key(key(KeyCode::Esc));
        assert_eq!(app.active.as_ref().unwrap().study.target, before);
        app.key(ch('l'));
    }
    app.key(ch('i'));
    app.key(ch('e'));
    type_app(&mut app, " (revised)");
    app.key(key(KeyCode::Esc));
    back(&mut app);
    let (_, target) = store.open_target(&app.picker.names[0]).unwrap();
    assert_eq!(target.source(), "## Book\n- Ch. 1: q and i (revised)");
    assert_eq!(target.phase(), Phase::Reviewing);
    assert_eq!(target.sessions().len(), 1);
}

#[test]
fn long_source_notes_page_independently_of_the_question_selection() {
    let mut target = StudyTarget::new("Book").unwrap();
    target.set_source(format!("Start\n{}End", "Reference\n".repeat(20)));
    target.add_question("First").unwrap();
    target.add_question("Second").unwrap();
    let mut study = StudyScreen::new(target);
    let mut terminal = Terminal::new(TestBackend::new(40, 12)).unwrap();
    study.key(key(KeyCode::Down));
    study.key(ch('i'));
    let text = draw_study(&mut terminal, &mut study);
    assert!(text.contains("Start") && !text.contains("End"));
    for _ in 0..10 {
        study.key(key(KeyCode::PageDown));
        draw_study(&mut terminal, &mut study);
    }
    assert!(screen(&terminal).contains("End"));
    study.key(key(KeyCode::Esc));
    assert_eq!(study.view.selected, 1);
}

#[test]
fn esc_flushes_and_refreshes_the_menu_for_switching_targets() {
    let temp = tempfile::tempdir().unwrap();
    let store = MarkdownStore::new(temp.path());
    let mut app = app_at_picker(&store);
    create_without_source(&mut app, "Physics");
    submit(&mut app, 'a', "What flows?");
    app.key(ch('r'));
    submit(&mut app, 'a', "Electric charge");

    // Cancel an unsubmitted edit instead of saving it.
    app.key(ch('a'));
    type_app(&mut app, "Discard this");
    assert!(app.key(ctrl('g')));
    assert!(app.active.as_ref().unwrap().returning.is_none());

    back(&mut app);
    assert_eq!(app.picker.names.len(), 1);
    let physics = app.picker.names[0].clone();
    create_without_source(&mut app, "Chemistry");
    back(&mut app);
    assert_eq!(app.picker.names.len(), 2);
    let index = app
        .picker
        .names
        .iter()
        .position(|name| *name == physics)
        .unwrap();
    for _ in 0..index {
        assert!(app.key(key(KeyCode::Down)));
    }
    let mut app = open_selected(app);
    let target = &app.active.as_ref().unwrap().study.target;
    assert_eq!(target.title(), "Physics");
    assert_eq!(target.phase(), Phase::Reading);
    assert_eq!(target.questions()[0].entry.len(), 1);
    assert_eq!(target.questions()[0].entry[0].text, "Electric charge");
    back(&mut app);
    assert!(!app.key(key(KeyCode::Esc))); // Existing quit shortcut at the menu.
    app.shutdown().unwrap();
}

#[test]
fn esc_closes_recall_and_notes_editors_before_it_can_leave() {
    let temp = tempfile::tempdir().unwrap();
    let mut app = app_at_picker(&MarkdownStore::new(temp.path()));
    create_without_source(&mut app, "Physics");
    submit(&mut app, 'a', "What flows?");
    app.key(ch('r'));
    app.key(ch('s'));
    submit(&mut app, 'a', "Charge");
    assert!(app.key(ch('e')));
    type_app(&mut app, " flows");
    assert!(app.key(key(KeyCode::Esc)));
    assert!(app.active.as_ref().unwrap().returning.is_none());
    back(&mut app);
    let mut app = open_selected(app);
    assert_eq!(
        app.active.as_ref().unwrap().study.target.phase(),
        Phase::Reciting
    );
    app.key(ch('f'));
    app.key(ch('3'));
    app.key(ch('n'));
    type_app(&mut app, "Revise units");
    assert!(app.key(key(KeyCode::Esc)));
    assert!(app.active.as_ref().unwrap().returning.is_none());
    back(&mut app);
    let app = open_selected(app);
    let target = &app.active.as_ref().unwrap().study.target;
    assert_eq!(target.phase(), Phase::Reviewing);
    let answer = target.sessions()[0]
        .answer(target.questions()[0].id)
        .unwrap();
    assert_eq!(answer.recall_bullets()[0].text, "Charge flows");
    assert_eq!(answer.review.notes, "Revise units");
    assert_eq!(answer.review.rating.unwrap().value(), 3);
    app.shutdown().unwrap();
}

#[test]
fn failed_return_keeps_the_target_and_can_retry_without_another_edit() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("blocked");
    fs::write(&root, "not a directory").unwrap();
    let mut app = app_at_picker(&MarkdownStore::new(&root));
    create_without_source(&mut app, "Physics");
    submit(&mut app, 'a', "Still here?");
    assert!(app.key(key(KeyCode::Esc)));
    let mut terminal = Terminal::new(TestBackend::new(80, 12)).unwrap();
    terminal.draw(|frame| app.render(frame)).unwrap();
    assert!(screen(&terminal).contains("Saving before returning to targets"));
    assert!(app.key(ch('r'))); // Don't edit while the final save is outstanding.
    await_poll(&mut app, |app| {
        app.active
            .as_ref()
            .is_some_and(|active| active.returning.is_none())
    });
    terminal.draw(|frame| app.render(frame)).unwrap();
    let text = screen(&terminal);
    assert!(text.contains("Save failed; still on target (Esc to retry)"));
    assert!(text.contains("Survey: Physics"));
    assert!(text.contains("Still here?"));

    fs::remove_file(&root).unwrap();
    back(&mut app);
    let app = open_selected(app);
    let target = &app.active.as_ref().unwrap().study.target;
    assert_eq!(target.phase(), Phase::Survey);
    assert_eq!(target.questions()[0].prompt, "Still here?");
    app.shutdown().unwrap();
}
