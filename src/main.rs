mod ui;

use std::{
    io::{self, IsTerminal},
    time::Duration,
};

use crossterm::event::{self, Event, KeyEventKind};
use eh_study::storage::MarkdownStore;
use ratatui::DefaultTerminal;

use ui::App;

fn main() -> io::Result<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(io::Error::other(
            "eh-study requires an interactive terminal",
        ));
    }

    let mut app = App::new(MarkdownStore::for_current_user()?);
    // try_init installs Ratatui's panic hook. Restore on ordinary errors too.
    let result = ratatui::try_init().and_then(|terminal| run(terminal, &mut app));
    let restored = ratatui::try_restore();
    // Disk I/O may take time; restore the terminal before waiting for the flush.
    let saved = app.shutdown();
    let result = result.and(restored);
    if result.is_err()
        && let Err(err) = &saved
    {
        eprintln!("{err}");
    }
    result.and(saved)
}

fn run(mut terminal: DefaultTerminal, app: &mut App) -> io::Result<()> {
    let mut redraw = true;
    loop {
        if app.poll() || redraw {
            terminal.draw(|frame| app.render(frame))?;
            redraw = false;
        }
        if !event::poll(Duration::from_millis(50))? {
            continue;
        }
        match event::read()? {
            Event::Key(key) if matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) => {
                if !app.key(key) {
                    return Ok(());
                }
                redraw = true;
            }
            Event::Resize(..) => redraw = true,
            _ => {}
        }
    }
}
