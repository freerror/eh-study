use ratatui::backend::Backend;

use super::*;

#[test]
fn question_editor_inserts_in_place_and_previews_renumbering() {
    let mut study = StudyScreen::new(StudyTarget::new("Topic").unwrap());
    submit_study(&mut study, 'a', "First");
    submit_study(&mut study, 'a', "Last");
    let last = study.target.questions()[1].id;
    study.key(key(KeyCode::Up));
    study.key(ch('a'));
    type_study(&mut study, "界 Middle");
    assert!(!study.key(key(KeyCode::Tab))); // An open editor keeps focus.

    let mut terminal = Terminal::new(TestBackend::new(48, 18)).unwrap();
    let text = draw_study(&mut terminal, &mut study);
    let rows: Vec<_> = text.lines().collect();
    let row = rows
        .iter()
        .position(|line| line.contains("Q2 界 Middle"))
        .unwrap();
    assert!(rows[row - 1].contains("Q1 First"));
    assert!(rows[row + 1].contains("Q3 Last"));
    let caret = terminal.backend_mut().get_cursor_position().unwrap();
    assert_eq!((caret.x, caret.y), (14, row as u16));
    assert_eq!(study.target.questions().len(), 2);

    assert!(study.key(key(KeyCode::Enter)));
    assert_eq!(study.target.questions()[2].id, last);
    assert_eq!(study.view.selected, 1);
    assert!(draw_study(&mut terminal, &mut study).contains("Q2 界 Middle"));
}

#[test]
fn bullet_editors_preview_the_exact_sibling_and_child_positions() {
    let mut study = StudyScreen::new(StudyTarget::new("Topic").unwrap());
    submit_study(&mut study, 'a', "Prompt");
    study.key(ch('r'));
    submit_study(&mut study, 'a', "Parent");
    submit_study(&mut study, 'a', "Next");
    study.key(key(KeyCode::Up));
    let mut terminal = Terminal::new(TestBackend::new(48, 18)).unwrap();
    study.key(ch('n'));
    type_study(&mut study, "Child");
    let text = draw_study(&mut terminal, &mut study);
    assert_between(&text, "  - Parent", "    - Child", "  - Next");
    assert!(study.key(key(KeyCode::Enter)));

    study.key(key(KeyCode::Up));
    study.key(ch('a'));
    type_study(&mut study, "Middle");
    let text = draw_study(&mut terminal, &mut study);
    assert_between(&text, "    - Child", "  - Middle", "  - Next");
    assert!(!study.key(key(KeyCode::Esc)));
    assert!(!draw_study(&mut terminal, &mut study).contains("Middle"));

    study.key(key(KeyCode::Up)); // Selected question inserts its first bullet.
    study.key(ch('a'));
    type_study(&mut study, "First");
    let text = draw_study(&mut terminal, &mut study);
    assert_between(&text, "Q1 Prompt", "  - First", "  - Parent");
    assert!(study.key(key(KeyCode::Enter)));
    study.key(ch('e'));
    type_study(&mut study, " edited");
    let text = draw_study(&mut terminal, &mut study);
    assert_between(&text, "Q1 Prompt", "  - First edited", "  - Parent");
    assert_eq!(text.matches("First").count(), 1);
}

fn assert_between(text: &str, before: &str, middle: &str, after: &str) {
    let rows: Vec<_> = text.lines().collect();
    let row = rows.iter().position(|line| line.contains(middle)).unwrap();
    assert!(rows[row - 1].contains(before));
    assert!(rows[row + 1].contains(after));
}

#[test]
fn mode_menu_validates_empty_targets_and_can_be_cancelled() {
    let mut study = StudyScreen::new(StudyTarget::new("Topic").unwrap());
    assert!(!study.key(key(KeyCode::Tab)));
    let mut terminal = Terminal::new(TestBackend::new(48, 12)).unwrap();
    let text = draw_study(&mut terminal, &mut study);
    for option in [
        "1: Survey (current)",
        "2: Reading",
        "3: Reciting",
        "4: Reviewing",
    ] {
        assert!(text.contains(option));
    }
    for choice in ['2', '3', '4'] {
        assert!(!study.key(ch(choice)));
        assert!(study.choosing_mode);
        assert!(
            study
                .notice
                .as_ref()
                .unwrap()
                .contains("add at least one question")
        );
    }
    assert!(!study.key(key(KeyCode::Esc)));
    assert!(!study.choosing_mode);
    assert_eq!(study.target.phase(), Phase::Survey);
}

#[test]
fn keyboard_switches_modes_and_reopens_the_paused_target() {
    let temp = tempfile::tempdir().unwrap();
    let mut app = app_at_picker(&MarkdownStore::new(temp.path()));
    app.key(ch('n'));
    type_app(&mut app, "Topic");
    app.key(key(KeyCode::Enter));
    app.key(ch('a'));
    type_app(&mut app, "Prompt");
    app.key(key(KeyCode::Enter));

    app.key(key(KeyCode::Tab));
    app.key(key(KeyCode::Esc));
    assert!(app.active.as_ref().unwrap().returning.is_none());
    for (choice, phase) in [
        ('3', Phase::Reciting),
        ('4', Phase::Reviewing),
        ('1', Phase::Survey),
        ('2', Phase::Reading),
    ] {
        app.key(key(KeyCode::Tab));
        app.key(ch(choice));
        assert_eq!(app.active.as_ref().unwrap().study.target.phase(), phase);
    }
    app.key(key(KeyCode::Esc));
    await_poll(&mut app, |app| {
        app.active.is_none() && app.picker.job.is_none()
    });
    let app = open_selected(app);
    let target = &app.active.as_ref().unwrap().study.target;
    assert_eq!(target.phase(), Phase::Reading);
    assert_eq!(target.sessions().len(), 1);
    app.shutdown().unwrap();
}
