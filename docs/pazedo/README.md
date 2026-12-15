# pazedo: a Zed fork that is a Paseo client

pazedo is a fork of [Zed](https://github.com/zed-industries/zed) that uses a
[Paseo](https://paseo.sh) daemon for workspaces, agent sessions and terminals, while Zed keeps
doing editing, files, language servers, git and search.

Docs in this folder:

- [development.md](./development.md): building, measurements, screenshots,
  the Paseo test daemon.
- [paseo-protocol.md](./paseo-protocol.md): the daemon protocol as `crates/paseo_client` uses
  it, with what was verified against a real daemon.
- [agent-sessions.md](./agent-sessions.md): how Paseo agents are shown with Zed's thread UI.
- [terminals.md](./terminals.md): how Paseo terminals are shown with Zed's terminal view.
- [todo.md](./todo.md): open work, in priority order.

This folder is outside `docs/src/`, so Zed's mdBook and docs automation ignore it.

## Repository layout and remotes

- The fork is https://github.com/jakubdyszkiewicz/pazedo (`origin`); Zed is the `upstream`
  remote.
- Fork code goes into new crates and fork tooling into `script/pazedo/`. Crates so far:
  `crates/paseo_client` (daemon protocol client; no gpui dependency) and `crates/paseo_ui`
  (the Paseo workspace sidebar, the store behind it, Paseo agent sessions shown with Zed's
  thread UI and Paseo terminals shown with Zed's terminal view; see
  [agent-sessions.md](./agent-sessions.md) and [terminals.md](./terminals.md)).
  Upstream files are changed only where there is no seam, and every such change is listed
  under [Upstream touch points](#upstream-touch-points).

## Syncing with upstream

Since 2026-11-29 Pazedo follows Zed's stable releases (the tags `v<major>.<minor>.<patch>`
without `-pre`, on the branches `v<major>.<minor>.x`), not `main`. Zed cuts a preview from
`main` each week and promotes the previous preview to stable, so stable is one to two weeks
behind `main`, and the commits it gets in between are fixes cherry-picked from `main`. The Zed
row of the versions table in the top-level `README.md` names the stable tag `main` is on.

Procedure (merge, not rebase), when Zed publishes a new stable release:

```sh
git fetch upstream --tags
git tag -l 'v*' --sort=-v:refname | grep -v -- -pre | head -1   # the newest stable tag
git switch main
git merge-base main <tag>        # must be the previous stable tag or older; see below
git merge <tag>                  # resolve conflicts in the touch points listed below
cargo build -p zed               # then run it and check the fork's UI on screen
```

Why merge rather than rebase: several agents may work in worktrees branched off `main` at the
same time; rebasing `main` would rewrite the commits they are based on. Merging also resolves
each conflict once, instead of replaying every fork commit on every sync.

`git merge` diffs both sides against their merge base, so it is only right when the base is
in the history of the stable tag `main` has now. Until 2026-11-22 the fork merged Zed's
`main`, up to `f126950f9d`, which is 54 commits past the point where `v1.30.x` branched off.
The move to `v1.30.2` was therefore merged with `f126950f9d` as the base, which took the fork's
changes and moved everything else to the stable tree. A plain merge of the first `v1.31`
release would pick `f126950f9d` again (it is in `v1.31`'s history) and undo the 54 commits
from `main` that `v1.31` contains. Merge that one, and any other merge whose `git merge-base`
is newer than the stable tag `main` has, with that tag as the base:

```sh
previous=v1.30.2                 # the stable tag main has now
tree=$(git merge-tree --write-tree --merge-base="$previous" main <tag> | head -n 1)
git read-tree -u -m HEAD "$tree" # conflicts stay in the files as <<<<<<< markers
git rev-parse '<tag>^{commit}' > "$(git rev-parse --git-dir)/MERGE_HEAD"
# resolve the markers (git merge-tree printed the conflicted files), git add, git commit
```

From `v1.31` on, each stable branch starts from a `main` commit after the previous one, so
`git merge` picks the right base again.

Keep `crates/zed/RELEASE_CHANNEL` at `dev` in every merge: Zed's stable branch sets it to
`stable`, and the merge of v1.30.2 took that change, so 0.1.3 and 0.1.4 were stable-channel
builds. On the stable channel the app uses Zed stable's single-instance port (opening Pazedo
while Zed runs hands the launch to Zed and exits), polls zed.dev for updates (which would
replace Pazedo with Zed), downloads Zed's remote server for SSH projects instead of uploading
the bundled one, and shows Zed's icon. Fixed 2026-12-05; `script/pazedo/bundle` now refuses
another channel.

When a merge conflicts in an upstream file, update the touch point entry below if the seam
moved.

Merges so far:

| Date | Upstream | Commits | Conflicts | Notes |
| --- | --- | --- | --- | --- |
| 2026-11-15 | `596dfdcf32` | 9 | none (`Cargo.toml`, `Cargo.lock` merged automatically) | Included an ACP SDK update (5.3.0) that reworked `acp_thread` and `agent_ui`'s conversation view, which the Paseo agent tabs reuse; the fork built without changes, its tests passed, and a mock agent ran in the dev build. The fork then changed 13 upstream files by about 290 lines (plus `Cargo.lock`), next to about 14,200 lines in its own crates. |
| 2026-11-22 | `f126950f9d` | 105 | `crates/onboarding/src/onboarding.rs` (upstream reshaped the welcome header; the Pazedo logo and title were put back into it), `crates/ui/src/components/ai/thread_item.rs` (upstream dropped `is_remote` next to the fork's `trailing_metadata`), `.rules` (upstream moved its rules to `AGENTS.md`; the fork's rules followed, see below), and three `.github/workflows` files the fork had deleted (kept deleted) | Upstream removed `Pane::set_can_navigate` (it did nothing) and `Pane::set_close_pane_if_empty` (panes now always ask to be closed when emptied); the Paseo panel dropped both calls. Its pane is not in the workspace's center, so nobody acts on that request and the empty panel still shows New Agent / New Terminal (checked in the dev build). Fork tests, clippy and the live daemon tests passed. |
| 2026-11-29 | `v1.30.2` (`610ea4b8de`) | 14 (the cherry-picks on `v1.30.x`; 54 commits of `main` past its branch point went back out) | `crates/ui/src/components/ai/thread_item.rs` (stable still has `is_remote`, next to the fork's `trailing_metadata`; kept both) and two `.github/workflows` files (kept deleted) | The move from `main` to stable, merged with `f126950f9d` as the base (see above). The fork's delta touches the same files as before. The fork built without changes; its tests, clippy and the live daemon tests (on a Paseo 0.18.1 test daemon) passed, the off-screen sidebar screenshots rendered, and a dev build loaded the test daemon's directory. Not checked on screen: this session had no Screen Recording permission. |
| 2026-12-05 | `v1.31.0` (`d62d34e767`) | 128 | `crates/ui/src/components/ai/thread_item.rs` (upstream dropped `is_remote`, already unused; kept the fork's `trailing_metadata`), `crates/zed/Cargo.toml` (upstream dropped `authors`; kept `default-run = "pazedo"`) and two `.github/workflows` files (kept deleted) | Merged with `v1.30.2` as the base, as described above, since `git merge-base` picked `f126950f9d`. `crates/zed/RELEASE_CHANNEL` stayed `dev`. The fork needed three fixes: upstream removed `Terminal::write_raw_output`, which Paseo terminal tabs use (restored as a touch point); an ACP elicitation's accepted content is now an `IndexMap` (the agent question form followed); and `Terminal::sync` takes a `MouseInputMode` (the fork's terminal test passes `ReportToTerminal`). The key-value store is now one database for all tests in a process, so a sidebar test that toggled the grouping leaked it into the next; sidebar tests set the grouping first. Fork tests, the terminal crate's tests, clippy and the live daemon tests (on a Paseo 0.19.2 test daemon) passed, and a dev build loaded the test daemon's directory. Not checked on screen. |
| 2026-12-15 | `v1.32.0` (`5304912865`) | 116 | `AGENTS.md` (upstream only changed its pull request and crash sections, which the fork removed; kept the fork's), `crates/zed/RELEASE_CHANNEL` (kept `dev`) and three `.github` files, one of them the new `publish_gpui.yml` (kept deleted) | A plain `git merge`: its base is `cd585371e8`, the point where `v1.31.x` branched off Zed's `main`, as expected from `v1.31` on. The fork built without changes. Fork tests, the `terminal` and `project_panel` tests, clippy (fork crates, `terminal`, `project_panel`, `title_bar`, `zed`) and the live daemon tests (on a Paseo 0.21.4 test daemon) passed, and the screenshot runner's live modes worked against that daemon on the merged build: a message sent to a mock agent streamed its reply into the tab, a terminal echoed typed input, and the worktree setup progress (running, completed, failed and its log) showed in the sidebar. Not checked on screen. |

## Upstream touch points

Every upstream file the fork changes, with the reason. Keep this list current; it is what
makes syncing tractable.

| File | Change | Why |
| --- | --- | --- |
| `Cargo.toml` | `crates/paseo_client`, `crates/paseo_ui`, `crates/type_ahead` in `members` and `[workspace.dependencies]` | Every new crate. Conflicts here are trivial: keep both sides, sorted. |
| `crates/zed/Cargo.toml` | `paseo_ui` dependency | For the sidebar registration below. |
| `crates/zed/src/zed.rs` | In `initialize_workspace`, register `paseo_ui::PaseoSidebar` instead of `sidebar::Sidebar` and open it; drop the `use sidebar::Sidebar` import. In `initialize_panels`, add `paseo_ui::PaseoPanel`. `ensure_agent_panel_for_workspace` returns early while `paseo_ui::REPLACES_ZED_AGENT_PANEL` is set | The Paseo sidebar replaces the threads sidebar; the Paseo panel (agent and terminal tabs in the left dock) replaces Zed's agent panel. The `sidebar` crate stays a dependency (`dump_workspace_info` is still used). The early return keeps Zed's agent-panel code compiled and untouched, so upstream changes to it merge cleanly. |
| `crates/ui/src/components/ai/thread_item.rs` | `ThreadItem::trailing_metadata`, an optional element at the end of the metadata row | The Paseo sidebar shows a workspace's pull request and CI state there (icons, not just text). Additive: unset, the row renders as before. |
| `crates/settings_content/src/settings_content.rs` | `PaseoSettingsContent` (`endpoint`, `name`, `ssh`, `daemons`, `dock`) and `PaseoDaemonContent`, a `paseo` field in `SettingsContent`, and `paseo` in its `flattened_deserialize!` list | Zed's settings are one typed struct, so the `paseo` section of settings.json has to be declared there. Additive. |
| `crates/settings/src/vscode_import.rs` | `paseo: None` in the `SettingsContent` it builds | The struct literal lists every field. One line. |
| `crates/zed/src/main.rs` | Read the data directory from `PAZEDO_USER_DATA_DIR` when `--user-data-dir` is not given, before the `--crash-handler` branch | Development builds (`script/pazedo/run-dev`) keep their data apart from Pazedo.app. They start through an app bundle, which cannot pass arguments, and a launcher script that adds them hides the app's windows from accessibility clients, so `open --env` sets the variable instead. The crash handler subprocess inherits the variable and writes to the logs directory, so the directory is set before it runs. |
| `crates/zed/Cargo.toml` | The binary is `pazedo` (`[[bin]] name`, `default-run`) | `main.rs` checks at compile time that the binary's name matches `paths::APP_NAME`. |
| `crates/paths/src/paths.rs` | `APP_NAME` is "Pazedo"; `state_dir`, `temp_dir` and `logs_dir` return `state`, `cache` and `logs` inside a custom data directory | The name gives Pazedo Zed's folder layout under its own name (`~/.config/pazedo`, `~/Library/Application Support/Pazedo`, …), as upstream's comment asks of forks. Upstream keeps state, cache and logs outside a `--user-data-dir`, so dev builds would share them with Pazedo.app. One constant and three early returns. |
| `crates/remote/src/transport.rs`, `crates/remote/src/transport/ssh.rs` | `bundled_remote_server` finds a remote server inside the app (`Contents/Resources/remote_server/<os>-<arch>.gz` and `version`); on the dev channel `ensure_server_binary` names the remote binary after that version, uploads the bundled server when the host lacks it, and deletes pazedo servers not uploaded for a week | The dev channel has no servers to download and only debug builds build one, so the release app would need servers copied to every host by hand. Naming the binary after the build makes a new app replace an old server. Additive: without a bundled server, the dev channel behaves as upstream. |
| `crates/agent_ui/src/thread_metadata_store.rs` | `handle_conversation_event` returns early for threads whose agent id is `paseo` | Zed records every open thread in its own thread database; Paseo already owns these agents' history, and Zed could not reopen the entries. Five lines. |
| `crates/terminal/src/terminal.rs` | `ForwardedInput`, a `forwarded_input_tx` field, `Terminal::forward_input`, two `else if` branches (in `write_to_pty` and the resize handler) and a test; since the v1.31.0 merge also `Terminal::write_raw_output` (upstream dropped it, keeping only `write_output`, which converts LF to CRLF) | A display-only terminal had nowhere to send keystrokes and resizes; with this, a Paseo terminal stream drives Zed's terminal view. About 30 lines plus the test, all additive. |
| `crates/settings_content/src/workspace.rs`, `crates/project_panel/src/project_panel_settings.rs`, `crates/settings/src/vscode_import.rs` | `project_panel.open_files_on_click` (`ProjectPanelOpenFilesOnClick`: `always`, `when_selected`), its field in `ProjectPanelSettings`, and `None` in the VS Code import's struct literal | A file opens, and a folder opens or closes, on the second click rather than the first. Not in the settings UI, which would need a renderer for the enum in `settings_ui` as well. |
| `crates/project_panel/src/project_panel.rs`, `crates/project_panel/Cargo.toml` | In the entry's click handler, a branch before opening a file: with `when_selected`, a single click on a file that isn't selected only selects it, and a branch before toggling a folder: with `when_selected`, only a double click toggles it. Type-to-find: `mod type_to_find` and a `type_to_find` field; `render` ends a search the selection left and adds the key listener and the search strip; `dispatch_context` adds `type_ahead` during a search; `cancel` and `open_permanent` end it first; a `type_ahead` dependency. Each hook has a `// Pazedo:` comment. | The search needs the panel's private state (visible entries, selection), so it lives in the crate, in its own file (`type_to_find.rs`, with its test), and the upstream file only gets one-line hooks. |
| `crates/title_bar/src/title_bar.rs` | An `extra_items` field, `TitleBar::add_item` and `TitleBar::workspace`, and the extra items rendered before the sign-in button and user menu | The AI usage indicator (`paseo_ui::usage`) is added to each title bar from outside, through `cx.observe_new::<TitleBar>`, and picks its daemon from the title bar's workspace. Marked `// Pazedo:`. |
| `crates/zed/src/main.rs` (init) | `paseo_ui::init(cx)` after `project_panel::init` | Registers the title bar observer and the window-wide sidebar actions before the first window opens. |
| `crates/agent_ui/src/conversation_view/thread_view.rs` | In `render_tool_call`, the header of a collapsible tool call without a location or card gets an id and an `on_click` that toggles its output; in `render_tool_call_label`, a tool call whose `_meta` has `pazedo_icon: "terminal"` gets the terminal icon (both `// Pazedo:`) | Finished Paseo commands are collapsible rows; the chevron alone did not take clicks, and the whole row is the bigger target, as a thinking block's header is. |
| `crates/agent_ui/src/conversation_view/thread_view.rs`, `crates/agent_ui/src/agent_ui.rs` | A `ThreadComposerBar` global (a render callback, `// Pazedo:`), exported from `agent_ui`; `ThreadView::render` adds its element just above the message editor | Lets `paseo_ui` show an agent's background work where Paseo's apps show it, above the message box, without copying the thread view. Other threads get nothing: the callback returns `None` for threads that are not Paseo's. About ten lines. |
| `assets/settings/default.json` | `title_bar.show_sign_in` defaults to `false`; `project_panel.open_files_on_click` defaults to `when_selected` (Zed's behaviour is `always`); `telemetry.diagnostics` and `telemetry.metrics` default to `false` | Pazedo doesn't use a Zed account, so the title bar's Sign In button is hidden; `"title_bar": { "show_sign_in": true }` brings it back. Telemetry is off so that a fork's crash reports and usage data don't go to Zed's servers under Zed's name. |
| `assets/keymaps/default-macos.json` | Entries at the end: `ProjectPanel && type_ahead` (backspace and space `null`, enter `project_panel::OpenPermanent`) for type-to-find, and bindings of cmd-n to `paseo_sidebar::NewWorkspace`, cmd-g to `paseo_sidebar::ToggleGrouping` and `cmd-)` (cmd-shift-0) to `paseo_sidebar::RevealActiveWorkspace` in `PaseoSidebar` and `Workspace`, `cmd-_` (cmd-shift-minus) to `paseo_sidebar::CollapseAll` and `cmd-+` (cmd-shift-=) to `paseo_sidebar::ExpandAll` in `PaseoSidebar`, ctrl-cmd-] to `paseo::NextWorkspace`, ctrl-cmd-[ to `paseo::PreviousWorkspace` and ctrl-cmd-p to `paseo::SwitchWorkspace` in `PaseoSidebar` and `Workspace`, and cmd-n to `paseo_panel::NewAgentOrTerminal` in `PaseoPanel`, `PaseoPanel > AcpThread` and `PaseoPanel > Terminal` | Agent and terminal tabs bind cmd-n themselves (new thread, new local terminal); an entry that matches as deep and comes later wins, which a binding registered in code cannot do (Zed clears those when it reloads the keymap). Keep them at the end of the file when merging. |
| `README.md` | Replaced with Pazedo's README | Zed's README described Zed. On merges, keep Pazedo's README. |
| `AGENTS.md` (also `CLAUDE.md`, a symlink to it; it was `.rules` until upstream renamed it in November 2026) | A Pazedo section at the top (what the fork is, where code goes, which daemons are safe to touch, building and verifying, traps, commits) and a short rules-hygiene note at the end; Zed's sections on pull requests, Sentry crash investigation and rules hygiene removed, and so is Zed's rule that agents add a review reminder to the top of `README.md` | Agents read this file first. Zed's Rust, GPUI and test-timer guidance is kept word for word: take upstream changes to it on merges, and drop changes to the removed sections. |
| `.github/` | Deleted | Zed's workflows, issue and discussion templates, pull request template and `FUNDING.yml` (a Sponsor button for Zed Industries) don't apply to the fork. On merges, keep it deleted (`git rm` the files upstream changed). Zed's `tooling/xtask` still generates workflows when run; don't run it. |
| `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md` | Replaced with Pazedo's | Zed's pointed to Zed's processes and code of conduct. On merges, keep Pazedo's. |
| `crates/zed/src/zed/app_menus.rs` | The app menu says Pazedo ("About Pazedo", "Hide Pazedo", "Quit Pazedo") and has no "Check for Updates"; the Help menu's bug report and repository go to Pazedo's GitHub repository, its documentation item is "Zed Documentation", and Zed's feature request, email, Twitter and jobs items are gone (all `// Pazedo:`) | A fork shouldn't present itself as Zed or send users to Zed's support. The dev channel has no updates, so "Check for Updates" did nothing. |
| `crates/zed/src/zed.rs` (About window) | The About window's title and headline use "Pazedo" instead of "About Zed" and the channel's name, "Zed Dev", and the headline shows Pazedo's version from `crates/zed/PAZEDO_VERSION` with Zed's after it (`// Pazedo:`) | The app's own name and version. `ReleaseChannel::display_name` is unchanged, as it is also the client name sent to language servers and agents, and so is Zed's own version (`AppVersion`), which extensions and remote servers depend on. |
| `crates/workspace/src/welcome.rs`, `crates/onboarding/src/onboarding.rs` | The welcome and onboarding pages show `assets/images/pazedo_logo.png` instead of Zed's logo, "Welcome to Pazedo" and "Zed as a client for Paseo" instead of Zed's tagline (`// Pazedo:`) | The app's own name and logo. Zed's logo is a one-colour SVG, so the icon is an image instead. |
| `crates/zed/resources/app-icon-dev.png`, `app-icon-dev@2x.png` | Replaced with Pazedo's icon, made by `script/pazedo/app-icon.swift` from `docs/pazedo/design/` | Pazedo builds the dev channel, so these are the icons its bundles, About window and Linux window use, with no code change. On merges, keep Pazedo's (rerun the script if upstream changes them). |

