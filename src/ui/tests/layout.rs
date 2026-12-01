use ratatui::{backend::Backend, layout::Position};

use super::*;

#[test]
fn picker_border_and_padding_enclose_content_and_editor_cursor() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_at_picker(&MarkdownStore::new(dir.path()));
    let mut terminal = Terminal::new(TestBackend::new(48, 18)).unwrap();
    terminal.draw(|frame| app.render(frame)).unwrap();

    let buffer = terminal.backend().buffer();
    for (x, y, symbol) in [(0, 0, "╭"), (47, 0, "╮"), (0, 17, "╰"), (47, 17, "╯")] {
        assert_eq!(buffer[(x, y)].symbol(), symbol);
    }
    assert_eq!(buffer[(0, 2)].symbol(), "│");
    assert_eq!(buffer[(1, 2)].symbol(), " ");
    assert_eq!(buffer[(2, 1)].symbol(), " ");
    assert_eq!(buffer[(4, 2)].symbol(), " ");
    assert_eq!(buffer[(5, 2)].symbol(), "e");
    let text = screen(&terminal);
    assert!(text.contains("Study library  ·  0 targets"));
    let footer = row_with(&text, "n: new");
    assert!(buffer[(5, footer)].modifier.contains(Modifier::BOLD));
    assert_eq!(buffer[(5, footer - 1)].symbol(), "─");
    assert_eq!(buffer[(5, 16)].symbol(), " ");

    assert!(app.key(ch('n')));
    type_app(&mut app, "界a");
    terminal.draw(|frame| app.render(frame)).unwrap();
    assert_eq!(terminal.backend().buffer()[(5, 3)].symbol(), "界");
    assert_eq!(
        terminal.backend_mut().get_cursor_position().unwrap(),
        Position::new(8, 3)
    );
}

#[test]
fn recall_bullet_cursor_tracks_the_framed_content() {
    let mut target = StudyTarget::new("Topic").unwrap();
    target.add_question("What did you learn?").unwrap();
    target.begin_reading().unwrap();
    target.start_recite().unwrap();
    let mut study = StudyScreen::new(target);
    study.key(ch('a'));
    study.key(ch('界'));

    let mut terminal = Terminal::new(TestBackend::new(48, 18)).unwrap();
    let text = draw_study(&mut terminal, &mut study);
    let row = row_with(&text, "│      - 界");
    assert_eq!(
        terminal.backend_mut().get_cursor_position().unwrap(),
        Position::new(11, row)
    );
}

#[test]
fn compact_picker_keeps_title_and_shortcuts_without_a_border() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_at_picker(&MarkdownStore::new(dir.path()));
    let mut terminal = Terminal::new(TestBackend::new(48, 8)).unwrap();
    terminal.draw(|frame| app.render(frame)).unwrap();

    let text = screen(&terminal);
    assert!(text.starts_with("eh-study · Targets"));
    assert!(text.contains("No targets listed"));
    assert!(text.contains("n: new") && text.contains("q: quit"));
    assert!(!text.contains('╭'));
    assert!(!text.contains("Study library"));
}

#[test]
fn study_strip_marks_the_current_mode_and_yields_space_on_narrow_screens() {
    let mut study = StudyScreen::new(StudyTarget::new("Topic").unwrap());
    submit_study(&mut study, 'a', "Prompt");
    let mut wide = Terminal::new(TestBackend::new(80, 22)).unwrap();
    let text = draw_study(&mut wide, &mut study);
    assert!(text.contains("[Survey]  ›  Read  ›  Recite  ›  Review"));
    let marker = row_with(&text, "▸ Q1 Prompt");
    assert_eq!(wide.backend().buffer()[(3, marker)].symbol(), "▸");

    study.key(ch('r'));
    let text = draw_study(&mut wide, &mut study);
    assert!(text.contains("Survey  ›  [Read]  ›  Recite  ›  Review"));

    let mut narrow = Terminal::new(TestBackend::new(32, 16)).unwrap();
    let text = draw_study(&mut narrow, &mut study);
    assert!(!text.contains("[Read]") && !text.contains('▸'));
    assert!(text.lines().any(|line| line.starts_with("│ Q1 Prompt")));
    assert!(text.contains("a: add bullet") && text.contains("q: quit"));
}

fn row_with(text: &str, needle: &str) -> u16 {
    text.lines()
        .position(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("{needle:?} missing from {text}")) as u16
}
