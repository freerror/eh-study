use ratatui::style::Color;

use super::*;

#[test]
fn review_shows_one_question_with_dimmed_entry_above_recall_and_one_advisory() {
    let mut target = StudyTarget::new("Electricity").unwrap();
    let first = target.add_question("What flows?").unwrap();
    target.add_question("Other prompt").unwrap();
    target.begin_reading().unwrap();
    target
        .set_entry(
            first,
            vec![EntryBullet {
                text: "# Electric charge".into(),
                children: vec![EntryBullet {
                    text: "Nested detail".into(),
                    children: vec![],
                }],
            }],
        )
        .unwrap();
    target.start_recite().unwrap();
    target.set_recall(first, "Charge flows").unwrap();
    let mut study = StudyScreen::new(target);
    assert!(!study.key(key(KeyCode::Down)));
    assert!(study.key(ch('f')));
    let mut terminal = Terminal::new(TestBackend::new(100, 20)).unwrap();
    let text = draw_study(&mut terminal, &mut study);
    assert!(text.contains("Question 1/2") && !text.contains("Other prompt"));
    assert!(text.contains("Rating: unrated"));
    assert!(text.contains("Notes — mistakes or points to revisit:"));
    assert!(text.find("Electric charge").unwrap() < text.find("Nested detail").unwrap());
    assert!(text.find("Nested detail").unwrap() < text.find("Charge flows").unwrap());
    assert_eq!(text.matches("Advisory similarity:").count(), 1);
    let buffer = terminal.backend().buffer();
    let entry_row = text
        .lines()
        .position(|line| line.contains("Electric charge"))
        .unwrap() as u16;
    let recall_row = text
        .lines()
        .position(|line| line.contains("Charge flows"))
        .unwrap() as u16;
    let advisory_row = text
        .lines()
        .position(|line| line.contains("Advisory similarity: Low (20%)"))
        .unwrap() as u16;
    assert!(buffer[(9, entry_row)].modifier.contains(Modifier::DIM));
    assert!(!buffer[(9, recall_row)].modifier.contains(Modifier::DIM));
    assert_eq!(buffer[(5, advisory_row)].fg, Color::Yellow);
    for label in ["Entry answer:", "Recited answer:", "Notes —"] {
        let row = text.lines().position(|line| line.contains(label)).unwrap() as u16;
        assert!(buffer[(5, row)].modifier.contains(Modifier::BOLD));
    }
    assert!(
        study.target.sessions()[0]
            .answer(first)
            .unwrap()
            .review
            .rating
            .is_none()
    );

    assert!(study.key(key(KeyCode::Right)));
    assert!(!study.key(key(KeyCode::Left)));
    assert!(study.key(ch('5')));
    assert!(!study.key(key(KeyCode::Right)));
    assert!(study.key(key(KeyCode::Left)));
    let text = draw_study(&mut terminal, &mut study);
    assert!(text.contains("Rating: 4/5 1─2─3─[4]─5"));
    assert!(text.contains("Advisory similarity: Low (20%)"));
    assert!(!study.key(key(KeyCode::Down)));
    let text = draw_study(&mut terminal, &mut study);
    assert!(text.contains("Question 2/2") && !text.contains("What flows?"));
    assert!(
        text.contains("Rating: unrated") && text.contains("Advisory similarity: Not comparable")
    );
}

#[test]
fn paging_long_review_never_moves_to_another_question() {
    let mut target = StudyTarget::new("Topic").unwrap();
    let first = target.add_question("First prompt").unwrap();
    target.add_question("Other prompt").unwrap();
    target.begin_reading().unwrap();
    target
        .set_entry(
            first,
            vec![EntryBullet {
                text: "paragraph ".repeat(60),
                children: vec![],
            }],
        )
        .unwrap();
    target.start_recite().unwrap();
    target.set_recall(first, "Endword").unwrap();
    target.end_recite().unwrap();
    let mut study = StudyScreen::new(target);
    let mut terminal = Terminal::new(TestBackend::new(30, 12)).unwrap();
    let mut pages = draw_study(&mut terminal, &mut study);
    for _ in 0..40 {
        study.key(key(KeyCode::PageDown));
        pages.push_str(&draw_study(&mut terminal, &mut study));
    }
    assert!(
        pages.contains("First prompt")
            && pages.contains("Endword")
            && pages.contains("Rating: unrated")
    );
    assert!(!pages.contains("Other prompt"));
    study.key(ch('n'));
    for c in "Revisit this".chars() {
        assert!(study.key(ch(c)));
    }
    assert!(draw_study(&mut terminal, &mut study).contains("Revisit this"));
    study.key(key(KeyCode::Esc));
    study.key(key(KeyCode::Down));
    assert!(draw_study(&mut terminal, &mut study).contains("Other prompt"));
}

fn text_field(app: &mut App, command: char, value: &str) {
    assert!(app.key(ch(command)));
    type_app(app, value);
    assert!(app.key(key(KeyCode::Enter)));
}

fn create_first_review(store: &MarkdownStore) {
    let mut app = app_at_picker(store);
    text_field(&mut app, 'n', "Physics");
    text_field(&mut app, 'a', "What flows?");
    app.key(ch('r'));
    text_field(&mut app, 'a', "Electric charge");
    app.key(ch('s'));
    text_field(&mut app, 'a', "Charge");
    app.key(ch('f'));
    app.key(ch('4'));
    app.key(ch('n'));
    type_app(&mut app, "Be more specific");
    app.key(key(KeyCode::Enter));
    type_app(&mut app, "quiz tomorrow"); // q must type into notes, not quit.
    app.key(key(KeyCode::Esc));
    assert!(!app.key(ch('q')));
    app.shutdown().unwrap();
}

fn assert_session(app: &App, index: usize, recall: &str, rating: u8, notes: &str) {
    let target = &app.active.as_ref().unwrap().study.target;
    let answer = target.sessions()[index]
        .answer(target.questions()[0].id)
        .unwrap();
    assert_eq!(answer.recall_bullets()[0].text, recall);
    assert_eq!(answer.review.rating.unwrap().value(), rating);
    assert_eq!(answer.review.notes, notes);
}

#[test]
fn full_keyboard_workflow_reopens_two_separate_reviews() {
    let temp = tempfile::tempdir().unwrap();
    let store = MarkdownStore::new(temp.path());
    create_first_review(&store);
    let notes = "Be more specific\nquiz tomorrow";
    let mut app = open_selected(app_at_picker(&store));
    assert_session(&app, 0, "Charge", 4, notes);
    assert_eq!(
        app.active.as_ref().unwrap().study.target.phase(),
        Phase::Reviewing
    );

    // Start again immediately after adjusting the first rating, potentially in
    // the same debounced save; the second session must not swallow the edit.
    app.key(key(KeyCode::Right));
    app.key(ch('s'));
    text_field(&mut app, 'a', "Electric");
    text_field(&mut app, 'n', "charge");
    app.key(ch('f'));
    let mut terminal = Terminal::new(TestBackend::new(80, 18)).unwrap();
    terminal.draw(|frame| app.render(frame)).unwrap();
    let text = screen(&terminal);
    assert!(text.contains("Session 2") && text.contains("Rating: unrated"));
    assert!(text.contains("Advisory similarity: High (100%)") && !text.contains("quiz tomorrow"));
    assert!(
        text.lines()
            .any(|line| line.starts_with("│        - charge"))
    );
    app.key(ch('2'));
    app.key(ch('n'));
    type_app(&mut app, "Review examples");
    assert!(!app.key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)));
    app.shutdown().unwrap();

    let mut app = open_selected(app_at_picker(&store));
    assert_eq!(
        app.active.as_ref().unwrap().study.target.sessions().len(),
        2
    );
    assert_session(&app, 0, "Charge", 5, notes);
    assert_session(&app, 1, "Electric", 2, "Review examples");
    terminal.draw(|frame| app.render(frame)).unwrap();
    let text = screen(&terminal);
    assert!(
        text.contains("Reviewing:")
            && text.contains("Rating: 2/5")
            && text.contains("Review examples"),
        "{text}"
    );
    app.shutdown().unwrap();
}
