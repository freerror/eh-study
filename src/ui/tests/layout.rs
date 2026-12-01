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
    assert_eq!(buffer[(2, 2)].symbol(), "e");
    assert!(
        screen(&terminal)
            .lines()
            .nth(14)
            .unwrap()
            .starts_with("│ n: new")
    );
    assert_eq!(buffer[(2, 16)].symbol(), " ");

    assert!(app.key(ch('n')));
    type_app(&mut app, "界a");
    terminal.draw(|frame| app.render(frame)).unwrap();
    assert_eq!(terminal.backend().buffer()[(2, 3)].symbol(), "界");
    assert_eq!(
        terminal.backend_mut().get_cursor_position().unwrap(),
        Position::new(5, 3)
    );
}

#[test]
fn multiline_recall_cursor_tracks_the_framed_content() {
    let mut target = StudyTarget::new("Topic").unwrap();
    target.add_question("What did you learn?").unwrap();
    target.begin_reading().unwrap();
    target.start_recite().unwrap();
    let mut study = StudyScreen::new(target);
    study.key(key(KeyCode::Enter));
    study.key(ch('a'));
    study.key(key(KeyCode::Enter));
    study.key(ch('界'));

    let mut terminal = Terminal::new(TestBackend::new(48, 18)).unwrap();
    let text = draw_study(&mut terminal, &mut study);
    let row = text
        .lines()
        .position(|line| line.starts_with("│ 界"))
        .unwrap();
    assert_eq!(
        terminal.backend_mut().get_cursor_position().unwrap(),
        Position::new(4, row as u16)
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
}
