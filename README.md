# eh-study

Turn something you’re reading into a set of questions you can answer from memory. eh-study is a keyboard-driven terminal app for studying at your own pace.

## Get started

With a current stable Rust toolchain (including Cargo), run this from the project folder in an interactive terminal:

```sh
cargo run --locked
```

1. **Pick a topic.** Press `n`, type a title, and press `Enter`. To resume an existing topic, select it and press `Enter`.
2. **Survey.** Skim your material and press `a` to add a question directly after the selection, or `e` to edit the selected prompt. Press `Enter` to save or `Esc` to cancel. Press `r` when you’re ready to read.
3. **Read.** Press `a` on a question to add its first bullet, or on a bullet to add a sibling after it. Press `n` on a bullet to add its first child, or `e` to edit it. Type in place and press `Enter` to save or `Esc` to cancel. Press `s` when you’re ready to recall.
4. **Recite.** Your answer notes are hidden. Select a question and press `Enter` to type what you remember. While typing, `Enter` adds a line and `Esc` returns to navigation without discarding your edits. Press `f` to finish.
5. **Review.** Compare your notes with what you recalled, rate yourself with `1`–`5` (5 means satisfied), and press `n` to jot down anything you missed. Press `Esc` when done editing notes, then `s` to start a fresh recall session.

Outside an editor, press `Tab` and choose `1`–`4` to switch modes in any order. Reciting and Reviewing resume the latest recall session (or create one if needed). Return to Survey to add or edit questions, or to Reading to add bullets. New questions join the next fresh session, not an existing one. Press `s` in Reading or Reviewing to start that fresh session.

Use `↑` / `↓` to move between items and `Page Up` / `Page Down` to scroll. The footer shows the keys for your current screen. Outside an editor, press `Esc` in a study target to save and return to the target menu, or press `q` to quit.

## Where your work goes

Progress is autosaved as local Markdown. Reopen the same topic to pick up where you left off. Files live in `~/.local/share/eh-study` by default, or in `$XDG_DATA_HOME/eh-study` if set to an absolute path. On Windows, look in `%LOCALAPPDATA%\eh-study`.
