# eh-study

Turn something you’re reading into a set of questions you can answer from memory. Study at your own pace in the terminal or the browser. Both use the same local Markdown library.

## Browser

**Docker quick start:** From the project folder, run:

```sh
docker compose up --build
```

The image includes Bun and the compiled Rust bridge. Compose uses host networking to keep the server on loopback. Use Docker Engine on Linux or enable **Host networking** in Docker Desktop 4.34 or newer. Stop with `Ctrl+C` and remove the container with `docker compose down`.

Notes persist in the Git-ignored `./data/` folder. To use a different host folder, replace the data mount with the commented example in [compose.yaml](compose.yaml) and run `docker compose up` again. Choose a folder you own: the service writes as its owner and assigns empty root-owned folders to the checkout owner. Compose uses this mount instead of your local `eh-study.json` settings.

**Without Docker:** With a current stable Rust toolchain and [Bun](https://bun.sh/), run:

```sh
bun run web
```

Open the printed address (default: `http://127.0.0.1:4317`) and choose **New target**. By default the browser app listens only on this computer, without a password. For other devices, use [home network access](#home-network-access). Set `EH_STUDY_WEB_PORT` if the default port is taken.

When creating a target, add optional **Source notes** such as an author, URL, or page range. Use plain text or Markdown. Expand **Source notes** beneath the target title in any mode to read or edit them. They are not questions or answers and do not affect review scores.

Click **Survey**, **Read**, **Recite**, or **Review** to change modes. The toolbar shows shortcuts for inline question and bullet editing. In Review, press `1`–`5` to rate your recall, then choose **Finish session** to move on to a fresh recall session. Use `↑` / `↓` or `j` / `k` to select an item, `←` / `→` or `h` / `l` to change modes, `m` then `1`–`4` to jump to a mode, and `Esc` to cancel a draft or return to the library. Review notes autosave as you type. `Tab` moves between browser controls.

### Home network access

Use the optional Docker Compose override on a trusted home server. It puts Bun on a private container loopback and publishes **only HTTPS on port 8443** through Caddy. The password protects the whole site, including the API. There is one shared library, not separate accounts. Do not forward this port to the internet.

1. Stop the default Compose service if running (`docker compose down`). Generate a hash interactively with `docker run --rm -it caddy:2.11-alpine caddy hash-password --algorithm argon2id`. Use a long, unique password.
2. Create `.env.lan` in the project folder (ignored by Git). Use the server’s private IPv4 address and paste the entire hash inside **single quotes** so Compose preserves the dollar signs. Do not put the password itself in this file.

   ```dotenv
   EH_STUDY_LAN_IP=192.168.1.23
   EH_STUDY_PASSWORD_HASH='paste the Argon2id hash here'
   ```

3. Start the server and copy out the public certificate of its local certificate authority. If the certificate is not ready on the first start, wait a few seconds and retry the `cp` command.

   ```sh
   docker compose --env-file .env.lan -f compose.yaml -f compose.lan.yaml up --build -d
   docker compose --env-file .env.lan -f compose.yaml -f compose.lan.yaml cp lan:/data/caddy/pki/authorities/local/root.crt ~/eh-study-root.crt
   ```

4. Transfer **only** `eh-study-root.crt` to each client over a trusted channel and trust it for websites. Keep the server’s `lan-tls` volume private: it holds the CA signing key. Open `https://192.168.1.23:8443` (substitute your IP), verify there is no certificate warning, and sign in as `study` with your password. Browsers remember HTTP Basic credentials; on a shared device use a private window and close all private windows when done.

To change the password, generate a new hash, update `.env.lan`, and repeat the start command. Stop with `docker compose --env-file .env.lan -f compose.yaml -f compose.lan.yaml down` (omit `-v` to keep the CA). Notes stay in the same server-side data folder as the default Compose setup.

## Terminal

With a current stable Rust toolchain (including Cargo), run this from the project folder in an interactive terminal:

```sh
cargo run --locked
```

1. **Pick a topic.** Press `n`, type a title, and press `Enter`. Add optional source notes, then press `Esc` to continue (or skip). To resume an existing topic, select it and press `Enter`. Press `i` in any mode to view source notes, `e` to edit them, and `Esc` to return.
2. **Survey.** Press `a` to add a question after the selection, `e` to edit it, or `d` to delete it. Press `r` when you’re ready to read.
3. **Read.** Press `a` on a question to add its first bullet, or on a bullet to add a sibling. On a bullet, press `n` to add a child, `e` to edit, or `d` to delete it and its children. Press `s` when you’re ready to recall.
4. **Recite.** Your reading notes are hidden. Use the same bullet shortcuts as in Reading. Press `f` outside the editor to finish.
5. **Review.** Compare your notes with what you recalled, rate yourself with `1`–`5` (5 means satisfied), and press `n` to jot down anything you missed. Press `Esc` to save the notes, then `s` to finish the session and open a fresh one.

While typing, press `Esc` or `Ctrl+S` to save. `Enter` also saves single-line fields, but inserts a newline in source and review notes. `Ctrl+G` cancels single-line drafts; both kinds of notes autosave as you type.

Outside an editor, use `←` / `→` (or `h` / `l`) to move between modes, or press `Tab` and choose `1`–`4`. Reciting and Reviewing resume the latest session (or create one if needed). New questions join the next fresh session. Deleted questions no longer appear in study or review, though older session files can still contain their answers.

Use `↑` / `↓` (or `k` / `j`) to move between items and `Page Up` / `Page Down` to scroll. Outside an editor, press `Esc` in a study target to save and return to the target menu, or `q` to quit.

## Where your work goes

Progress is autosaved as local Markdown. Reopen the same topic in either app to pick up where you left off. Use one app at a time when editing a target; the two apps do not coordinate simultaneous writes.

Both apps default to `data/` in this repository. Git ignores that directory, so back it up separately. To change libraries for the terminal and non-Docker browser app, close both apps and edit [eh-study.json](eh-study.json):

- `data_dir` sets the library folder. Use an absolute path or a path relative to the config file.
- Set `use_native_storage` to `true` to ignore `data_dir` and use the previous per-user location: `$XDG_DATA_HOME/eh-study` (or `~/.local/share/eh-study` if unset or relative), or `%LOCALAPPDATA%\eh-study` on Windows.

Changing the setting does not move existing notes. To use a separate config without editing the tracked file, set `EH_STUDY_CONFIG` to its path.
