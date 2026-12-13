# eh-study

Turn something you’re reading into a set of questions you can answer from memory. Study at your own pace in the terminal or the browser. Both use the same local Markdown library.

## Browser

### Quick start with Docker

From the project folder, run:

```sh
docker compose up --build
```

Docker sets up HTTPS automatically. On first use, import `certs/eh-study-root.crt` into your browser or system as a trusted certificate authority for websites. Then open **[https://127.0.0.1:8443](https://127.0.0.1:8443)** and choose **New target**.

Only this computer can connect by default. For other devices, see [Home network access](#home-network-access). Press `Ctrl+C` to stop. Your notes stay in `data/`.

### Without Docker

With a current stable Rust toolchain and [Bun](https://bun.sh/), run:

```sh
bun run web
```

Open the printed address (default: `http://127.0.0.1:4317`). This runs locally without a password. Set `EH_STUDY_WEB_PORT` if the port is taken.

### Using the browser app

When creating a target, add optional **Source notes** such as an author, URL, or page range. Use plain text or Markdown. Expand **Source notes** beneath the target title in any mode to read or edit them. They are not questions or answers and do not affect review scores.

Click **Survey**, **Read**, **Recite**, or **Review** to change modes. The toolbar shows shortcuts for inline question and bullet editing. In Review, press `1`–`5` to rate your recall, then choose **Finish session** to move on to a fresh recall session. Use `↑` / `↓` or `j` / `k` to select an item, `←` / `→` or `h` / `l` to change modes, `m` then `1`–`4` to jump to a mode, and `Esc` to cancel a draft or return to the library. Review notes autosave as you type. `Tab` moves between browser controls.

In **Recite**, select a bullet and press `p` or click **Personal insight** to mark or unmark your own idea. It stays labeled in Review and in the session Markdown. The similarity score skips only marked bullets, not their unmarked children.

### Home network access

To share one library on your home network, set up a password on the Docker host:

1. Run `docker run --rm -it caddy:2.11-alpine caddy hash-password --algorithm argon2id` and enter a unique password.
2. Create `.env` in the project folder (or rename your existing `.env.lan`). Use your server’s private IPv4 address and paste the **hash**, not the password, between the single quotes:

   ```dotenv
   EH_STUDY_LAN_IP=192.168.1.23
   EH_STUDY_PASSWORD_HASH='paste the full hash here'
   ```

3. Run `docker compose up --build`. On each device, securely copy and trust `certs/eh-study-root.crt` from the server. Open `https://192.168.1.23:8443` using your server’s IP and sign in as **study** with your password.

Do not forward this port to the internet. Share only the public `.crt` file. `docker compose down` keeps the certificate authority; adding `-v` deletes it and requires trusting a new one.

## Terminal

With a current stable Rust toolchain (including Cargo), run this from the project folder in an interactive terminal:

```sh
cargo run --locked
```

1. **Pick a topic.** Press `n`, type a title, and press `Enter`. Add optional source notes, then press `Esc` to continue (or skip). To resume an existing topic, select it and press `Enter`. Press `i` in any mode to view source notes, `e` to edit them, and `Esc` to return.
2. **Survey.** Press `a` to add a question after the selection, `e` to edit it, or `d` to delete it. Press `r` when you’re ready to read.
3. **Read.** Press `a` on a question to add its first bullet, or on a bullet to add a sibling. On a bullet, press `n` to add a child, `e` to edit, or `d` to delete it and its children. Press `s` when you’re ready to recall.
4. **Recite.** Your reading notes are hidden. Use the same bullet shortcuts as in Reading. Press `p` on a bullet to toggle **Personal insight**. Review labels these ideas and excludes them from similarity scoring. Press `f` outside the editor to finish.
5. **Review.** Compare your notes with what you recalled, rate yourself with `1`–`5` (5 means satisfied), and press `n` to jot down anything you missed. Press `Esc` to save the notes, then `s` to finish the session and open a fresh one.

While typing, press `Esc` or `Ctrl+S` to save. `Enter` also saves single-line fields, but inserts a newline in source and review notes. `Ctrl+G` cancels single-line drafts; both kinds of notes autosave as you type.

Outside an editor, use `←` / `→` (or `h` / `l`) to move between modes, or press `Tab` and choose `1`–`4`. Reciting and Reviewing resume the latest session (or create one if needed). New questions join the next fresh session. Deleted questions no longer appear in study or review, though older session files can still contain their answers.

Use `↑` / `↓` (or `k` / `j`) to move between items and `Page Up` / `Page Down` to scroll. Outside an editor, press `Esc` in a study target to save and return to the target menu, or `q` to quit.

## Where your work goes

Progress is autosaved as local Markdown. Reopen the same topic in either app to pick up where you left off. Use one app at a time when editing a target; the two apps do not coordinate simultaneous writes.

Both apps default to `data/` in this repository. Git ignores that directory, so back it up separately. To use a different folder with Docker, replace the `./data` mount in [compose.yaml](compose.yaml) with the commented example and choose a folder you own.

For the terminal and non-Docker browser app, close both apps and edit [eh-study.json](eh-study.json):

- `data_dir` sets the library folder. Use an absolute path or a path relative to the config file.
- Set `use_native_storage` to `true` to ignore `data_dir` and use the previous per-user location: `$XDG_DATA_HOME/eh-study` (or `~/.local/share/eh-study` if unset or relative), or `%LOCALAPPDATA%\eh-study` on Windows.

Changing the setting does not move existing notes. To use a separate config without editing the tracked file, set `EH_STUDY_CONFIG` to its path.
