use std::{fs, time::Instant};

use crossterm::event::{KeyCode, KeyModifiers};
use eh_study::{EntryBullet, Phase};
use ratatui::{Terminal, backend::TestBackend, style::Modifier};
use unicode_width::UnicodeWidthStr;

use super::*;

mod layout;
mod menu;
mod modes;
mod prompts;
mod recite;
mod review;
mod shortcuts;

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn ch(c: char) -> KeyEvent {
    key(KeyCode::Char(c))
}

fn ctrl(c: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL)
}

fn type_study(study: &mut StudyScreen, text: &str) {
    for c in text.chars() {
        assert!(!study.key(ch(c)));
    }
}

fn submit_study(study: &mut StudyScreen, command: char, text: &str) {
    assert!(!study.key(ch(command)));
    type_study(study, text);
    assert!(study.key(key(KeyCode::Enter)));
}

fn screen(terminal: &Terminal<TestBackend>) -> String {
    let buffer = terminal.backend().buffer();
    buffer
        .content()
        .chunks(usize::from(buffer.area.width))
        .map(|row| {
            // Wide glyphs cover subsequent columns on a real terminal. The
            // test backend can retain stale symbols in those covered cells.
            let mut text = String::new();
            let mut column = 0;
            while let Some(cell) = row.get(column) {
                let symbol = cell.symbol();
                text.push_str(symbol);
                column += symbol.width().max(1);
            }
            text
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn draw_study(terminal: &mut Terminal<TestBackend>, study: &mut StudyScreen) -> String {
    let notice = study.notice.clone();
    terminal
        .draw(|frame| view::study(frame, study, notice.as_deref()))
        .unwrap();
    screen(terminal)
}

#[test]
fn survey_requires_explicit_transition_and_keeps_the_question_outline() {
    let mut study = StudyScreen::new(StudyTarget::new("# Circuits").unwrap());
    let mut terminal = Terminal::new(TestBackend::new(48, 12)).unwrap();
    let text = draw_study(&mut terminal, &mut study);
    assert!(text.contains("Survey: Circuits"));
    assert!(text.contains("a: add question"));
    assert!(!study.key(ch('r')));
    assert!(draw_study(&mut terminal, &mut study).contains("add at least one question"));

    study.key(ch('a'));
    assert!(!study.key(key(KeyCode::Enter)));
    assert!(draw_study(&mut terminal, &mut study).contains("question prompt must not be blank"));
    type_study(&mut study, "cancel me");
    assert!(!study.key(ctrl('g')));
    assert!(study.target.questions().is_empty());
    submit_study(&mut study, 'a', "## Why do circuits need a return path?");
    assert_eq!(study.target.phase(), Phase::Survey);
    assert!(study.key(ch('r')));
    assert_eq!(study.target.phase(), Phase::Reading);
    let text = draw_study(&mut terminal, &mut study);
    assert!(text.contains("Reading: Circuits"));
    assert!(text.contains("Q1 Why do circuits need a return path?"));
    assert!(text.contains("a: add bullet"));
    assert!(!text.contains("r: begin reading"));
}

#[test]
fn keyboard_adds_and_edits_bullets_without_losing_children_or_siblings() {
    let mut study = StudyScreen::new(StudyTarget::new("Circuits").unwrap());
    submit_study(&mut study, 'a', "First question");
    submit_study(&mut study, 'a', "Second question");
    assert_eq!(study.view.selected, 1);
    assert!(study.key(ch('r')));
    assert_eq!(study.view.selected, 0);
    submit_study(&mut study, 'a', "## First answer");
    submit_study(&mut study, 'n', "Child detail");
    study.key(key(KeyCode::Up)); // first answer
    submit_study(&mut study, 'a', "Sibling answer");
    study.key(key(KeyCode::Up)); // child
    study.key(key(KeyCode::Up)); // first answer
    assert!(!study.key(ch('e')));
    study.key(key(KeyCode::Home));
    study.key(key(KeyCode::Right));
    study.key(key(KeyCode::Delete)); // Change ## to #.
    study.key(key(KeyCode::End));
    type_study(&mut study, " updated");
    assert!(study.key(key(KeyCode::Enter)));

    let entry = &study.target.questions()[0].entry;
    assert_eq!(entry[0].text, "# First answer updated");
    assert_eq!(entry[0].children[0].text, "Child detail");
    assert_eq!(entry[1].text, "Sibling answer");
    assert!(study.target.questions()[1].entry.is_empty());

    let mut terminal = Terminal::new(TestBackend::new(62, 14)).unwrap();
    let text = draw_study(&mut terminal, &mut study);
    assert!(text.contains("  - First answer updated"));
    assert!(text.contains("    - Child detail"));
    assert!(text.find("Sibling answer").unwrap() < text.find("Second question").unwrap());
    let row = text
        .lines()
        .position(|line| line.contains("First answer updated"))
        .unwrap() as u16;
    let buffer = terminal.backend().buffer();
    assert_eq!(buffer[(3, row)].symbol(), "▸");
    assert!(
        buffer[(9, row)]
            .modifier
            .contains(Modifier::BOLD | Modifier::REVERSED)
    );
}

#[test]
fn narrow_outline_pages_through_long_nested_items_and_keeps_controls_visible() {
    let mut target = StudyTarget::new("Topic").unwrap();
    let first = target
        .add_question("Question with a very long title that wraps")
        .unwrap();
    target.add_question("Second prompt").unwrap();
    target.begin_reading().unwrap();
    let mut long = EntryBullet {
        text: format!(
            "### Deeper {} {} Finalword",
            "encyclopedic".repeat(10),
            "界".repeat(13)
        ),
        children: vec![],
    };
    for depth in (1..=4).rev() {
        long = EntryBullet {
            text: format!("Level {depth}"),
            children: vec![long],
        };
    }
    target.set_entry(first, vec![long]).unwrap();
    let mut study = StudyScreen::new(target);
    let mut terminal = Terminal::new(TestBackend::new(22, 11)).unwrap();

    let first_page = draw_study(&mut terminal, &mut study);
    assert!(first_page.contains("Q1 Question with a"));
    assert!(first_page.contains("very long title"), "{first_page}");
    assert!(first_page.contains("e: edit bullet"));
    assert!(first_page.contains("PgUp/PgDn: scroll"));
    let mut pages = first_page;
    for _ in 0..20 {
        study.key(key(KeyCode::PageDown));
        pages.push_str(&draw_study(&mut terminal, &mut study));
    }
    for expected in [
        "- Level 1",
        "-5 Deeper",
        "encyclopedic",
        "界界",
        "Finalword",
        "Q2 Second prompt",
    ] {
        assert!(
            pages.contains(expected),
            "{expected:?} missing from {pages}"
        );
    }
    study.key(key(KeyCode::Down));
    assert_eq!(study.view.selected, 6);
    for _ in 0..20 {
        study.key(key(KeyCode::PageUp));
        draw_study(&mut terminal, &mut study);
    }
    assert!(screen(&terminal).contains("Q1 Question with a"));
}

fn await_poll(app: &mut App, ready: impl Fn(&App) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !ready(app) {
        assert!(
            Instant::now() < deadline,
            "background operation did not complete"
        );
        app.poll();
        thread::sleep(Duration::from_millis(5));
    }
}

fn type_app(app: &mut App, text: &str) {
    for c in text.chars() {
        assert!(app.key(ch(c)));
    }
}

fn app_at_picker(store: &MarkdownStore) -> App {
    let mut app = App::new(store.clone());
    await_poll(&mut app, |app| app.picker.job.is_none());
    app
}

fn create_without_source(app: &mut App, title: &str) {
    app.key(ch('n'));
    type_app(app, title);
    app.key(key(KeyCode::Enter));
    app.key(key(KeyCode::Esc));
}

fn open_selected(mut app: App) -> App {
    app.key(key(KeyCode::Enter));
    await_poll(&mut app, |app| app.picker.job.is_none());
    assert!(app.active.is_some(), "{:?}", app.picker.status);
    app
}

#[test]
fn picker_creates_and_reopens_saved_phase_and_entry_after_quit() {
    let temporary = tempfile::tempdir().unwrap();
    let store = MarkdownStore::new(temporary.path().join("missing"));
    let mut app = app_at_picker(&store);
    assert!(app.picker.names.is_empty());
    create_without_source(&mut app, "Quantum questions");
    assert!(!app.key(ch('q')));
    app.shutdown().unwrap();

    let mut app = open_selected(app_at_picker(&store));
    assert_eq!(
        app.active.as_ref().unwrap().study.target.phase(),
        Phase::Survey
    );
    app.key(ch('a'));
    type_app(&mut app, "Which quantities are conserved?");
    app.key(key(KeyCode::Enter));
    app.key(ch('r'));
    app.key(ch('a'));
    type_app(&mut app, "Charge");
    app.key(key(KeyCode::Enter));
    assert!(!app.key(ch('q')));
    app.shutdown().unwrap();

    let app = open_selected(app_at_picker(&store));
    let target = &app.active.as_ref().unwrap().study.target;
    assert_eq!(target.phase(), Phase::Reading);
    assert_eq!(target.title(), "Quantum questions");
    assert_eq!(
        target.questions()[0].prompt,
        "Which quantities are conserved?"
    );
    assert_eq!(target.questions()[0].entry[0].text, "Charge");
    app.shutdown().unwrap();
}

#[test]
fn save_failure_is_visible_and_reported_again_if_exit_flush_fails() {
    let temporary = tempfile::tempdir().unwrap();
    let root = temporary.path().join("not-a-directory");
    fs::write(&root, "block saves without special permissions").unwrap();
    let mut app = app_at_picker(&MarkdownStore::new(root));
    create_without_source(&mut app, "Example");
    await_poll(&mut app, |app| {
        app.active.as_ref().unwrap().save_error.is_some()
    });
    let mut terminal = Terminal::new(TestBackend::new(45, 11)).unwrap();
    terminal.draw(|frame| app.render(frame)).unwrap();
    assert!(screen(&terminal).contains("Save failed:"));
    assert!(app.key(ch('a')));
    type_app(&mut app, "Edits still work?");
    assert!(app.key(key(KeyCode::Enter)));
    assert!(!app.key(ch('q')));
    assert!(
        app.shutdown()
            .unwrap_err()
            .to_string()
            .starts_with("Save failed on exit:")
    );
}
