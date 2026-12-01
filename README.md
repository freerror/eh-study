# eh-study

Turn something you’re reading into a set of questions you can answer from memory. eh-study is a keyboard-driven terminal app for studying at your own pace.

## Get started

With a current stable Rust toolchain (including Cargo), run this from the project folder in an interactive terminal:

```sh
cargo run --locked
```

1. **Pick a topic.** Press `n`, type a title, and press `Enter`. To resume an existing topic, select it and press `Enter`.
2. **Survey.** Press `a` to add a question after the selection, `e` to edit it, or `d` to delete it. Press `r` when you’re ready to read.
3. **Read.** Press `a` on a question to add its first bullet, or on a bullet to add a sibling. On a bullet, press `n` to add a child, `e` to edit, or `d` to delete it and its children. Press `s` when you’re ready to recall.
4. **Recite.** Your reading notes are hidden. Use the same bullet shortcuts as in Reading. Press `f` outside the editor to finish.
5. **Review.** Compare your notes with what you recalled, rate yourself with `1`–`5` (5 means satisfied), and press `n` to jot down anything you missed. Press `Esc` to save the notes, then `s` to start a fresh recall session.

While typing, press `Esc` or `Ctrl+S` to save. `Enter` also saves single-line fields, but inserts a newline in review notes. `Ctrl+G` cancels single-line drafts; review notes autosave as you type.

Outside an editor, use `←` / `→` (or `h` / `l`) to move between modes, or press `Tab` and choose `1`–`4`. Reciting and Reviewing resume the latest session (or create one if needed). New questions join the next fresh session. Deleted questions no longer appear in study or review, though older session files can still contain their answers.

Use `↑` / `↓` (or `k` / `j`) to move between items and `Page Up` / `Page Down` to scroll. Outside an editor, press `Esc` in a study target to save and return to the target menu, or `q` to quit.

## Where your work goes

Progress is autosaved as local Markdown. Reopen the same topic to pick up where you left off. Files live in `~/.local/share/eh-study` by default, or in `$XDG_DATA_HOME/eh-study` if set to an absolute path. On Windows, look in `%LOCALAPPDATA%\eh-study`.
