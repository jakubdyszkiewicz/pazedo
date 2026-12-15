# Developing pazedo

How to build, run and check pazedo, and how each feature was verified. The notes are dated and
name the setup they were checked on:

- the build machine: a Mac mini M1 (8 cores, 16 GB RAM, 256 GB internal SSD, macOS 27.0.1),
  where every measurement here comes from;
- the test daemon: a throwaway Paseo daemon with a mock agent provider (see "Paseo test daemon"
  below), used for anything that starts, stops or changes agents;
- the real daemon: a Paseo daemon on the build machine running real agents, only read from;
- the dev box: a remote Linux x86_64 machine running another Paseo daemon, reached over
  Tailscale and SSH, only read from.

## Toolchain

Follows `docs/src/development/macos.md`:

- Xcode 27.2 from the App Store, selected with
  `sudo xcode-select --switch /Applications/Xcode.app/Contents/Developer`, license accepted,
  `xcodebuild -runFirstLaunch` and `xcodebuild -downloadComponent MetalToolchain` run.
  The command line tools alone are not enough: they have no `metal` compiler, and gpui compiles
  its shaders at build time.
- `brew install rustup cmake`. Homebrew's rustup is keg-only, so put it on `PATH`:
  `export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"`. The toolchain version
  comes from `rust-toolchain.toml` (1.98.1) and installs on the first `cargo` call.

Without Xcode, `cargo build -p zed --features gpui_platform/runtime_shaders` builds anyway: the
shaders are then compiled when the app starts. Switching that feature on or off only rebuilds
`gpui_apple`, `gpui_macos`, `gpui_platform` and `zed`.

## Build measurements

Measured 2026-11-14 at upstream `99c890d39d`, `cargo build -p zed` (debug, default `-j 8`),
with `/usr/bin/time -l`:

| | Measured |
| --- | --- |
| Cold build | 10 min 10 s wall, 38 min user CPU |
| Peak memory of one process (the link) | 6.1 GB RSS |
| `target/` after one debug build | 24 GB |
| `target/debug/zed` binary (now `target/debug/pazedo`) | 1.16 GB |
| `~/.rustup` + `~/.cargo` | 2.3 GB + 1.5 GB |
| Rebuild after enabling compile-time Metal shaders | 27 s (4 crates) |

The linker warns `__eh_frame section too large (max 16MB) to encode dwarf unwind offsets in
compact unwind table`; harmless for development.

Disk: the internal SSD is too small for Zed's build output (a day of debug builds grew
`target/debug` to 108 GB, 60 GB of it `incremental/`). Since 2026-11-14 `target` is a symlink
to `/Volumes/dev/pazedo-target` on the external SSD (APFS, USB, about 94 MB/s for many small
files). The symlink keeps absolute paths unchanged, so cargo's fingerprints stayed valid when
the directory moved. Builds fail while the disk is unplugged. `rm -rf target/debug/incremental`
is a safe way to reclaim space: it is only cache. Each worktree has its own `target/`; point it
at the external disk too.

## Release app

```sh
script/pazedo/bundle --install      # release build, target/release/Pazedo.app, ~/Applications
script/pazedo/bundle --skip-build --install   # re-bundle only
```

`--fast` builds with Zed's `release-fast` profile instead (no LTO, 16 codegen units), made
incremental with limited debug info by the script (Cargo's `CARGO_PROFILE_RELEASE_FAST_*`
variables, so `Cargo.toml` is unchanged), into `target/release-fast/Pazedo.app`: for test builds.
`script/pazedo/release` only uses `target/release/Pazedo.app`, so a fast build is never
published.
Measured 2026-12-05 with the remote servers reused: the first `--fast` build took 22 min 37 s
(everything compiled once for the profile; `target/release-fast` added about 25 GB), and a
rebuild after a change in `paseo_ui` 1 min 7 s to 1 min 27 s, of which Cargo took 18 to 36 s and
the rest is bundling and signing the 470 MB binary. A full release build after such a change is
the app's 15 min 40 s, the servers now reused. Not verified: how a fast build runs compared
with a release one (it has no LTO).

On the Mac mini, `target` is a symlink to the external USB disk (`/Volumes/dev/pazedo-target`),
and `target/release-fast` inside it is a symlink back to the internal disk
(`~/dev/pazedo-target/release-fast`), since 2026-12-05. Measured that day, four rebuilds after
the same one-line `paseo_ui` change each: on the external disk Cargo took 31 to 57 s (42 s on
average) and the whole bundle 65 to 85 s (74 s); on the internal disk Cargo took 16 to 36 s
(16.5 s after the first run) and the bundle 20 to 39 s (20 s). Copying it with `ditto` kept the
timestamps, so Cargo rebuilt nothing after the move. A cold `--fast` build (empty
`release-fast`, remote servers reused, same code) took 18 min 2 s on the internal disk (Cargo
17 min 56 s) against 22 min 37 s on the external one (Cargo 21 min 46 s): about 20% faster,
where a small rebuild was 3.5 times as fast. Cold builds spend most of their time compiling.

Both modes reuse the remote servers when nothing they are built from changed: the script lists
the repository's crates `remote_server` depends on (`cargo tree`, 99 of them on 2026-12-05; not
the Paseo crates, `project_panel` or `git_ui`) plus `assets` (the server embeds
`assets/settings` and `assets/keymaps`), the Cargo files, the toolchain and the release channel,
and compares them with the commit the servers' version file names. Servers built from a checkout
with uncommitted changes (version with a timestamp) are always rebuilt. Before this, every build
rebuilt both servers, because `remote_server`'s build script embeds the commit: on 2026-12-05 a
build after `paseo_ui` changes took 15 min 40 s for the app and 6 min 50 s and 6 min 56 s for
the servers.

Measured 2026-11-14 (first release build, `target` on the external disk): 20 min 41 s wall,
2 h 9 min user CPU, peak RSS 8.2 GB (the thin-LTO link), `target/release` 18 GB, binary 374 MB,
app 357 MB. The app is ad-hoc signed and on the dev channel (no auto-update).

`paths::APP_NAME` is "Pazedo" (and so the binary is `pazedo`, which a compile-time check in
`crates/zed/src/main.rs` requires), so the app has Zed's folder layout under its own name and
shares nothing with an installed Zed: settings, keymap and themes in `~/.config/pazedo`, data
(databases, extensions, language servers) in `~/Library/Application Support/Pazedo`, logs in
`~/Library/Logs/Pazedo/Pazedo.log`, cache in `~/Library/Caches/Pazedo`, state in
`~/.local/state/Pazedo`. The daemon is a setting in `~/.config/pazedo/settings.json` (see
"Connecting to a daemon" below). Until 2026-11-15 the app instead set `PAZEDO_USER_DATA_DIR`
to `~/Library/Application Support/Pazedo` in its `Info.plist`, which put its settings in
`…/Pazedo/config`; move them to `~/.config/pazedo` when updating from such a build:

```sh
mkdir -p ~/.config/pazedo
mv ~/Library/Application\ Support/Pazedo/config/* ~/.config/pazedo/
```

First launch asks whether to trust the opened project (Zed's restricted mode), because the
data directory is new.

### Versions and releases

Pazedo has its own version, in `crates/zed/PAZEDO_VERSION` (semver, 0.x while it is early).
`bundle` writes it to the app's `CFBundleShortVersionString`, and the About window shows it
with the Zed version after it ("Pazedo 0.1.0 (Zed 1.30.0)"). Zed's own version in
`crates/zed/Cargo.toml` stays as upstream has it: extensions and remote servers depend on it,
and upstream merges update it.

Releases are built on a Mac, not in GitHub Actions, which stay disabled for the repository.
GitHub's free macOS runners are 3-core M1s with little disk, and Zed itself builds on larger
runners from Namespace. To release:

1. Bump `crates/zed/PAZEDO_VERSION`, commit and push.
2. Run `GITHUB_TOKEN=… script/pazedo/release`. It refuses to run unless `HEAD` is
   `origin/main` with a clean tree and the tag `pazedo-v<version>` is unused. It builds the
   bundle, zips it with `ditto` (which keeps the signature), and uploads it to a new draft
   release whose notes name the commit, Zed's version and the Paseo protocol version.
   `--skip-build` reuses `target/release/Pazedo.app` if it was built from `HEAD`.
3. Check the draft on GitHub and publish it there; publishing creates the tag.
4. Run `GITHUB_TOKEN=… script/pazedo/tap`. It writes `Casks/pazedo.rb` in
   [jakubdyszkiewicz/homebrew-tap](https://github.com/jakubdyszkiewicz/homebrew-tap) for the
   published release, with the zip's sha256 as GitHub computed it, and pushes it. Users install
   with `brew install jakubdyszkiewicz/tap/pazedo`, and `brew upgrade` follows the cask.

The app is ad-hoc signed and not notarized, so macOS quarantines the download. The README and
the release notes tell users to run `xattr -dr com.apple.quarantine` on it. An app built from
source is not quarantined.

Verified 2026-11-17 with the first release, 0.1.0 (draft, built from `b353665ac1`): the script
passed its checks, built the app in 32 min wall, zipped it (193 MB) and created the draft. The
upload step then failed, because `/bin/sh`'s `echo` expanded the `\n` escapes in GitHub's JSON
reply (fixed: the script uses `printf`), so the zip was attached by hand with the same API call.
The zip, unpacked with `ditto`, passes `codesign --verify --deep --strict`, reports version
0.1.0 and holds both remote servers. The About window of a debug build reads "Pazedo 0.1.0 (Zed
1.30.0) (debug)".

Verified 2026-11-21 with 0.1.1 (built from `cbf967707b`): a full run of the script built the app,
reports version 0.1.1, passes `codesign --verify --deep --strict`, and created the draft with
the 184 MB zip uploaded, with a GitHub App installation token as `GITHUB_TOKEN`. Not verified:
downloading a release on another Mac and opening it after the `xattr` step.

0.1.2 (2026-11-22, built from `32d16462b2`) was built first with `bundle` (39 min after a merge
of upstream, which rebuilt nearly everything), then released with `release --skip-build`: an
installation token lasts an hour, less than a build plus upload can take. The app reports 0.1.2
and passes `codesign --verify --deep --strict`, and the draft has the 185 MB zip. A debug build
of 181 GB had filled the 238 GB build disk during the merge; deleting `target/debug` freed it.

0.1.3 (2026-11-29, built from `2f2b9d3a4d`), the first release on a stable Zed (1.30.2) and on
Paseo 0.18.1, was built the same way: `bundle` took 40 min after the move to Zed's stable
branch, then `release --skip-build` created the draft with the 194 MB zip, whose sha256 GitHub
computed the same as the local file's. The app reports 0.1.3 and passes `codesign --verify
--deep --strict`. Not verified: launching the release app (only the debug build was run, and
this session could not capture the screen).

0.1.4 (2026-12-03, built from `3343c6f6fa`) was built with `bundle` (about 30 min), then released
with `release --skip-build`; the draft was published through GitHub's API and `tap` pushed the
cask. The 194 MB zip's sha256 on GitHub matches the local file's, and the app reports 0.1.4 and
passes `codesign --verify --deep --strict`. Not verified: launching the release app.

0.1.5 (2026-12-05, built from `65a5de1c4c`), on Zed 1.31.0 and Paseo protocol 0.19.2 and back on
the dev channel, was built cold after the merge with `bundle`: 41 min 6 s (app 20 min 10 s,
remote servers 10 min 39 s and 9 min 52 s). The merge's debug rebuild had left 9.8 GB on the build
disk, so the stale `target/release` (79 GB) and `target/remote_server` (27 GB) were deleted
first. Released with `release --skip-build`; the published notes add a paragraph for 0.1.3 and
0.1.4 users about the channel. The 196 MB zip's sha256 on GitHub matches the local file's, and
the app reports 0.1.5 and passes `codesign --verify --deep --strict`. `tap` pushed the cask. Not
verified: launching the release app.

0.1.6 (2026-12-15, built from `9f101d20eb`), on Zed 1.32.0 and Paseo protocol 0.21.4, was built
with `bundle` after the merge: 36 min 29 s (app 19 min 58 s, remote servers 8 min 2 s each,
rebuilt since the merge changed their inputs). `target/debug/incremental` (82 GB) was deleted
first, leaving 104 GB free. Released with `release --skip-build`; a "What's new" list was added
to the notes and the release published through GitHub's API, and `tap` pushed the cask. The
197 MB zip's sha256 on GitHub matches the local file's, and the app reports 0.1.6, passes
`codesign --verify --deep --strict` and holds both remote servers. Not verified: launching the
release app.

The cask uses Homebrew 7's `postflight_steps` to run `xattr -dr com.apple.quarantine` on the
installed app, and lists Pazedo's folders for `brew uninstall --zap`. Verified 2026-11-29 with
0.1.2 and Homebrew 7.0.17, on the cask written to a local copy of the tap and tapped under
another name: `brew style` passes; `brew audit --online --new` fails only on rules for
Homebrew's own casks (the app is not notarized, the repository is not notable enough); `brew
livecheck` finds 0.1.2; `brew install --cask --appdir=<temporary folder>` downloaded the zip,
matched its sha256, and left an app with no quarantine attribute that passes `codesign --verify
--deep --strict` and reports 0.1.2. Not verified: launching the installed app (Pazedo.app was
running), installing from the pushed tap, and an upgrade from one release to the next.

### App icon

The icon is the folded "P" in `docs/pazedo/design/`, a generated concept image on a pale
backdrop. `swift script/pazedo/app-icon.swift` cuts its tile out and places it on macOS's icon
grid (an 824px tile in a 1024px canvas, transparent around it, with a drop shadow), writing
`crates/zed/resources/app-icon-dev@2x.png` and `app-icon-dev.png`: the dev channel's icons,
which `bundle` and `run-dev` turn into `Pazedo.icns` and the About window embeds. Release and
dev builds share it. The script also writes `assets/images/pazedo_logo.png` (the tile alone),
which the welcome and onboarding pages show.

The app menu, Help menu, About window, welcome page and onboarding page use Pazedo's name and
logo instead of Zed's (see "Upstream touch points" in `docs/pazedo/README.md`). Zed's name
stays where it names Zed itself: its documentation, its AI plans, the "Zed Agent", settings
descriptions and other text deeper in the UI.

Verified 2026-11-16 in a debug build with a fresh data directory, against the test daemon: the
onboarding and welcome pages show the Pazedo logo, "Welcome to Pazedo" and "Zed as a client for
Paseo"; the About window is titled "About Pazedo" and shows the icon and "Pazedo 1.30.0
(debug)"; the app and Help menus list the items above (read through System Events).

Verified 2026-11-16: both PNGs are 1024 and 512 px with alpha, the tile's edges have no light
rim on white or black, its size matches Zed's icon, the "P" reads at 16 to 256 px on light
and dark backgrounds, and the `.icns` built as the scripts do reads back as 1024 px with alpha.
Not verified yet: the icon in the Dock of a running `Pazedo.app` or `run-dev` build, and in the
About window (which needs a rebuild, as the PNG is embedded).

## Remote server for SSH projects

Opening a folder on another machine over SSH (Zed's remote development) needs Zed's remote
server on that machine, built from the same source as the app. Official Zed downloads its
server from zed.dev; pazedo is on the dev channel, which has nothing to download.

`script/pazedo/bundle` builds servers for Linux x86_64 and Apple Silicon macOS
(`PAZEDO_REMOTE_SERVER_TARGETS` changes the list) with `script/pazedo/remote-server` and puts
them in `Pazedo.app/Contents/Resources/remote_server` (`linux-x86_64.gz`, `macos-aarch64.gz`
and a `version` file: the commit, plus a timestamp when the tree had uncommitted changes).
Connecting to a host, the app uploads the matching server as
`~/.zed_server/zed-remote-server-dev-<version>` unless it is already there, so every new build
replaces the server on its next connection, and deletes pazedo servers that no build has
uploaded for a week (`crates/remote/src/transport.rs`, `bundled_remote_server`). Linux servers
are static musl binaries cross-compiled with zig and cargo-zigbuild, like Zed's own dev setup;
macOS servers build natively and are ad-hoc signed after stripping.

A debug build has no bundled servers: it builds one from source on connect (Zed's default for
debug builds) or, with `ZED_BUILD_REMOTE_SERVER=false`, uses
`~/.zed_server/zed-remote-server-dev-build` on the remote; the header of
`script/pazedo/remote-server` has the commands to install one there.

Measured 2026-11-15 on the Mac mini M1: first build 12 min 10 s wall, 57 min
user CPU, peak RSS 7.6 GB, `target/remote_server` 5.5 GB; the binary is 679 MB with debug info,
90 MB stripped, 36 MB gzipped.

## Running a dev build

```sh
cargo build -p zed
script/pazedo/run-dev ~/dev/pazedo-sandbox     # stops a running dev build first
```

`run-dev` copies the binary into `.pazedo-dev/PazedoDev.app` (git-excluded through
`.git/info/exclude`) and starts that, with the data directory `.pazedo-dev/data`
(`PAZEDO_USER_DATA_DIR`, like `--user-data-dir`: settings in its `config`, logs in its `logs`),
so it shares nothing with Pazedo.app or Zed. Not `target/`: an app started from the external disk
blocks until someone answers macOS's "access files on a removable volume" prompt. And not
outside the repository: debug builds find their assets by walking up from the executable to
the directory with `.git`. A debug build that panics still reads debug info from `target/`
for the backtrace, which triggers that prompt.

## Connecting to a daemon

pazedo connects to the daemon named in settings.json, and reconnects when the setting changes:

```json
"paseo": { "endpoint": "100.64.0.1:6767" }
```

The endpoint is `host:port`, `ws://host:port/ws`, or a Unix socket path. Without it pazedo does
not connect and the sidebar says so. The `PAZEDO_PASEO_ENDPOINT` environment variable overrides
the setting; `run-dev` uses that so a dev build, which shares `~/.config/zed` with any other dev
build, always talks to the test daemon. The setting lives in Zed's `SettingsContent`
(`crates/settings_content`, an upstream touch point); `paseo_ui::PaseoSettings` reads it.

`run-dev` starts the build with `PAZEDO_PASEO_ENDPOINT=127.0.0.1:6868`, the test daemon, and
`PAZEDO_AGENT_PROVIDER=mock` / `PAZEDO_AGENT_MODEL=one-minute-stream` for agents created from
Zed, unless the variables are already set. It also forwards `PAZEDO_AGENT_HISTORY_LIMIT` and
`RUST_LOG` when set (`open` passes no other environment). With `PAZEDO_AGENT_PROVIDER` set, the
sidebar's + menu lists that provider first.

### Daemon on another machine

For a daemon on another machine, `ssh` names the SSH host its folders are on:

```json
"paseo": {
  "endpoint": "100.64.0.2:6767",
  "ssh": "root@dev-box"
}
```

`ssh` takes what Zed's "Connect to SSH server" takes (`user@host`, `ssh -p 2222 user@host`); a
matching `ssh_connections` entry adds its nickname, arguments and port forwards. Workspaces
then open as Zed remote projects through `MultiWorkspace::find_or_create_workspace`, behind
Zed's connection dialog, and all workspaces of the daemon share one SSH connection. The panel
and the sidebar match a window to a Paseo workspace only when its project is on the daemon's
host (`store::is_on_daemon_host`), so a local folder never shows a remote workspace of the same
path. Add Project picks a folder from the daemon's `directory_suggestions_request` instead of
the native dialog. The remote needs pazedo's remote server (see "Remote server for SSH
projects" above). With `PAZEDO_PASEO_ENDPOINT` set, `PAZEDO_PASEO_SSH` replaces the setting;
`run-dev` forwards it, and `ZED_BUILD_REMOTE_SERVER=false` keeps a debug build from building
its own remote server:

```sh
PAZEDO_PASEO_ENDPOINT=100.64.0.2:6767 PAZEDO_PASEO_SSH=root@dev-box \
  ZED_BUILD_REMOTE_SERVER=false script/pazedo/run-dev
```

Verified 2026-11-15 against the dev box (Ubuntu 24.04, x86_64, root's shell is fish):
workspaces of a checkout and of a Paseo worktree opened over SSH with their remote files and
agents; gopls ran on the box (hover worked in a trusted project); the folder picker listed
`/root/dev`.

### Daemon password

A daemon with a password (`paseo daemon set-password`, then `paseo daemon restart`; or
`PASEO_PASSWORD` in its environment) refuses Pazedo's `hello` until it sends one. Pazedo then
shows the daemon as "Password required", with Enter Password… in the sidebar. The typed
password is tried at once and saved only after the daemon accepts it; a refused one shows "…
rejected the password" and the prompt again. The client does not retry refused credentials on
its own (`Event::Rejected` in `paseo_client`); it waits for `Client::set_auth` and
`Client::reconnect_now`.

On connecting, Pazedo sends the saved password for the endpoint, else, for a daemon on this
machine (a Unix socket, `localhost`, a loopback address or an address of one of this machine's
interfaces, such as its own Tailscale address), the daemon's local credential from
`$PASEO_HOME/local-credential` (default `~/.paseo`), which the daemon accepts like its password,
so Pazedo needs no password for a daemon on the same machine. Passwords never go to settings.json:
release builds keep them in the macOS Keychain under `paseo://<endpoint>`; debug builds use Zed's
development credentials file (`<config dir>/development_credentials`), as Zed's own debug builds
do, because every rebuild is signed differently and the Keychain would ask for access each
time. Pazedo.app is ad-hoc signed per build too, so after an update macOS may ask once whether
it may read the saved password; Always Allow lasts until the next build.

The password travels in plain text inside the WebSocket (`ws://`); only use it over Tailscale,
SSH or another encrypted link.

Verified 2026-11-15 in a dev build against the test daemon with a password: the sidebar asked
for it, a wrong one was refused and not saved, the right one connected and was saved, a restart
connected with the saved password, and with no saved password and `PASEO_HOME` set to the test
daemon's home it connected with the local credential. The log shows only the two refusals,
never the password. The Keychain path of release builds was not exercised here.

### Grouping

The sidebar header's group button (list-tree icon), or cmd-g in the focused sidebar
(`paseo_sidebar::ToggleGrouping`), switches between grouping by project (the default) and by
status, as Paseo's app does: Needs input, Failed, Ready to review, Working,
Done, most recent status change first, across all daemons. Each status has the same
collapsible header as a project. Status rows show their branch, project and (with several
daemons) daemon. The choice is kept in Zed's key-value store
(`pazedo_sidebar_grouping`), per data directory. cmd-g is bound only in the sidebar, as
upstream's threads sidebar binds it; elsewhere it stays Find Next. Verified 2026-11-16 in a dev
build: cmd-g in the focused sidebar switched to status groups and back.

Grouping by project lists the projects of all daemons together, by name. As in Paseo's app, a
repository on several daemons is one project: daemons give a project a `projectKey` from its
git remote (`remote:github.com/owner/repo`; a folder without a remote gets a key of its daemon
and path), and projects with the same key merge, unless one daemon has two projects with that
key. The merged project takes its name from the first daemon in the settings. Once the listed
projects span several daemons, each workspace row names its daemon. New Workspace on a project
of several daemons first asks which machine the workspace goes on. Verified 2026-11-15 with a
scratch clone of a repository (only its remote URL) on the test daemon, merged with the dev box's
clone of it, and a new workspace created through the machine menu on the test daemon.

### Panel position

The Paseo panel's dock menu (right-click its status bar icon: Dock Left, Right or Bottom) writes
`"paseo": { "dock": "right" }` to settings.json, and the panel docks there from then on, also
after a restart. Zed's dock only moves a panel when the settings change, which is why Zed's own
panels keep their position in settings too; until 2026-11-15 the Paseo panel kept it in memory,
and the menu did nothing. Verified 2026-11-15 in a dev build: Dock Right moved the panel and its
icon to the right and wrote the setting, and a restart kept it there.

### Keyboard

The sidebar has the key contexts `PaseoSidebar` and `menu`, so Zed's list keys work in it once
it has focus: up and down move the selection (outlined), home and end jump to the ends, enter
opens the selected workspace or collapses the selected project or status section, left
collapses a section or moves from a workspace to its section, right expands one or moves into
it, escape hands focus back, and cmd-n starts a new workspace in the project of the selected row (a
workspace or a project; the open workspace's project otherwise), like the project's + button,
including its machine menu for a project on several daemons (`paseo_sidebar::NewWorkspace`,
bound in Zed's default macOS keymap). The new-workspace picker offers the project's local
checkout, a worktree of each open pull request ("Worktree of PR #52" with its title, from the
daemon's `forge.search`, up to 50), and a new worktree off each branch, in that order; typing
filters pull requests by number, title or branch. When the daemon cannot list them (its machine
is not signed in to GitHub with `gh`, or the repository is not on GitHub), the picker's footer
says why. Covered by `test_new_workspace_offers_pull_requests` (2026-12-05); not verified with a
real pull request, because neither daemon on this Mac is signed in to GitHub. While the daemon creates
the workspace and Pazedo opens it, the sidebar shows a row with a spinner at the top, like a
clone's: "Checking out PR #52 of agency…", "Creating a worktree of agency from main…" or
"Creating a workspace in agency…"; it goes when the workspace is open (then the rename starts)
or the creation fails. A PR checkout took about 10 s on the user's dev box, with nothing on
screen before this row. Covered by `test_a_workspace_being_created_has_a_row_until_it_ends`
(2026-12-05); not seen in a build. A workspace created from the sidebar opens and then starts
renaming, with the daemon's name (its worktree's) selected, so typing names it and escape keeps
it. Verified 2026-11-15 in a dev build: cmd-n on a workspace row opened its project's picker,
a local checkout was created and renamed by typing.

A new worktree runs the project's setup commands (`worktree.setup` in its `paseo.json`, such as
starting a docker container) after the daemon has created it, so after the creating row is
gone. Meanwhile the workspace row shows a spinner and "Setting up" next to its branch, and
"Setup failed" (red) or "Setup blocked" (a pull request from another repository, which the
daemon does not set up until allowed) afterwards; nothing once setup has completed, or when
there is none. The row reads the workspace's `setupStatus`, which the daemon re-sends when it
changes. Hovering the label shows each command so far (later ones are not known until they
start) with a check, a spinner or a cross, its time (a running command's counts up from when
Pazedo first saw it running, so it starts late if Pazedo connected mid-command), its exit code
if it failed, the last lines of the running or failed command's output and the daemon's error.
Clicking the label, or Show Setup Log in the row's menu, opens the workspace and the whole log
in a read-only tab. The store follows a workspace's setup (`workspace.setup.subscribe.request`)
while its `setupStatus` is running, failed or blocked, again after reconnecting, and releases
the subscription once setup completed or the workspace went away. Failed setups cannot be run
again: the daemon's `workspace.setup.run.request` only runs a blocked setup.

Verified 2026-12-14 against the 0.19.2 test daemon with worktrees of
`~/dev/pazedo-sandbox-setup` (setup `echo`, `sleep 25`, `echo`; the `failing-setup` branch ends
in `exit 1`): first `setupStatus` alone with `paseo_debug watch` (`None`, `Running`, then
`Completed` or `Failed`), then the whole feature with the screenshot runner's live mode
(`PAZEDO_PASEO_ENDPOINT=127.0.0.1:6868 PAZEDO_SCREENSHOT_SETUP=1 PAZEDO_SCREENSHOT_HOVER=150,677`,
then `script/pazedo/paseo-test workspace create --isolation worktree --path
~/dev/pazedo-sandbox-setup --worktree-slug setup-run1 --new-branch setup-run1`, adding `--base
failing-setup` for a failure). Pazedo's store received the snapshot (first command completed,
`sleep 25` running), the row and its tooltip showed it, the snapshot was dropped when setup
completed, and for the failing branch the tooltip showed the failure and a click opened the log
tab. The fixture scenarios (`sidebar-setup-running-tooltip.png`,
`sidebar-setup-failed-tooltip.png`, `setup-log.png`) show a docker-like run. Not seen in a
running dev build (this session had no Screen Recording permission), and the blocked state was
not seen live, since that needs a pull request from a fork. Checked again 2026-12-15 against a
0.21.4 test daemon with the live mode: a completed and a failed setup. Typing letters in the focused sidebar searches the workspaces'
titles (letters in order, ignoring case; runs of letters, word starts and early matches rank
higher) and selects the best match without hiding the others, scrolling to it. The typed
letters show at the bottom of the sidebar, red when nothing matches; backspace takes one back,
enter opens the selected workspace, escape ends the search, and up and down end it and move on
from the found row. Verified 2026-11-15 in a dev build. The search itself (matching, the
query, the strip) is the `type_ahead` crate, shared with the project panel. Focusing the sidebar with `multi_workspace::FocusWorkspaceSidebar`
(cmd-alt-; by default) selects the open workspace's row. The Paseo panel has the key context
`PaseoPanel`. Focusing it (`paseo_panel::ToggleFocus`, or switching to an agent tab) puts the
cursor in the agent's message box, as activating a thread does in Zed's agent panel. Cmd-n
anywhere in the panel, including an agent's message box and a terminal, opens its New Agent or
Terminal menu (`paseo_panel::NewAgentOrTerminal`, bound in Zed's default macOS keymap), or the
New Agent menu of an empty panel, which has no tab bar; outside
the panel cmd-n still makes a new file. Verified 2026-11-15 in a dev build: cmd-n from an agent's
message box opened the menu, and escape returned to the message box. Neither needs changes to Zed's keymaps: the list keys are bound globally (up,
down, enter, escape) and in the `menu` context (left, right).

cmd-shift-0 (`paseo_sidebar::RevealActiveWorkspace`, bound as `cmd-)` in the `Workspace` and
`PaseoSidebar` contexts: macOS reports a shifted digit as its character, so a `cmd-shift-0`
binding never matches, as a `cmd-!` binding for cmd-shift-1 shows) reveals the open workspace, like the project panel's reveal of the open file: it opens
and focuses the sidebar (as `FocusWorkspaceSidebar` does, so escape goes back), expands the
project or status section the workspace is under, selects its row and scrolls to it. The
sidebar notes, while rendering, which collapsed section each hidden workspace is under, so
expanding follows the same grouping as the list. The window-wide handler is registered on every
Zed workspace by `paseo_ui::init` and waits for the workspace's update to end (opening the
sidebar updates every workspace). Covered by
`test_revealing_the_open_workspace_expands_its_project`, which dispatches the action; build 20
bound `cmd-shift-0`, which did nothing.

The command palette has `paseo: new workspace`, `paseo: rename workspace` and `paseo: archive
workspace` (`paseo::NewWorkspace`, `paseo::RenameWorkspace`, `paseo::ArchiveWorkspace`, no
default keys). In the focused sidebar they act on the selected workspace row, anywhere else on
the open workspace. New and rename open and focus the sidebar. New first asks for the project:
a picker of the connected daemons' projects in the sidebar's order (one entry per daemon for a
project on several, named after the daemon), filtered by typing, with the selected row's project
(the sidebar) or the open workspace's selected. Then comes the project's local checkout or
worktree picker, and the new workspace starts renaming, as from the + button (cmd-n in the
sidebar still skips the project picker). Rename reveals the workspace's row and edits its title
in place, as the pencil button does. Archive asks first, with the same question as the row's menu, and leaves the
sidebar as it is. Like reveal, the window-wide handlers are registered on every Zed workspace.
Covered by `test_revealing_the_open_workspace_expands_its_project` (2026-11-30): rename from the
editor pane opens the sidebar and edits the open workspace's title with its name selected, and
rename in the sidebar edits the selected row instead. The project picker (2026-12-05) is covered
by `test_next_and_previous_workspace_follow_the_sidebar_order`: it lists both projects with the
open workspace's selected, and confirming another opens that project's checkout or worktree
picker. Not verified in a dev build: the sessions that added them could not drive the app.
Archive has no test.

ctrl-cmd-] and ctrl-cmd-[ (`paseo::NextWorkspace`, `paseo::PreviousWorkspace`, "paseo: next
workspace" and "paseo: previous workspace" in the command palette) open the workspace after or
before the open one in the sidebar's order, wrapping around: by project, the projects by name
and each project's workspaces pinned and then newest first; by status, the sections in order
and each section's most recently changed first (connected daemons only, as the sidebar shows).
Workspaces in collapsed sections count too, and the sections stay collapsed. The sidebar
needn't be open. ctrl-cmd-p (`paseo::SwitchWorkspace`, "paseo: switch workspace") is the file
finder for workspaces: a picker with the workspaces opened from Pazedo most recently first (then
the rest in the sidebar's order), each with its project (and machine, with several daemons).
The open workspace is listed first, marked "open", and the one before it is selected, so enter
goes back. Typing filters by name and project with the sidebar's type-to-find matching. The
recent list holds workspace ids, up to 100, in Zed's key-value store
(`pazedo_recent_workspaces`); a workspace counts as opened when the sidebar, these actions or
the switcher open it, and the open workspace is recorded when the switcher opens (for one opened
at startup). The bindings are in the `Workspace` and `PaseoSidebar` contexts of Zed's default
macOS keymap. The orders share their sorting with the sidebar's rendering (`status_buckets`,
`merged_projects`, `sort_project_rows`). Covered by
`test_next_and_previous_workspace_follow_the_sidebar_order` (2026-12-05): both orders, next,
previous and wrapping, and the switcher's order, preselection, filtering and opening. The
switcher opens the chosen workspace after it has closed: opening a workspace on another
machine shows Zed's connection modal, which replaces the switcher, and doing that while the
switcher handled enter panicked (found by the user 2026-12-05 in a release build, switching to
a workspace on the dev box; the test only opens local workspaces, so it did not catch it).

Zed's actions for resizing the focused dock resize the sidebar while it has focus:
`workspace::IncreaseActiveDockSize` and `DecreaseActiveDockSize` by their `px` (the UI font size
for 0, as for docks), within the width the sidebar allows when dragged, and
`workspace::ResetActiveDockSize` back to the default width. The sidebar is outside the
`Workspace` element, so a binding in the `Workspace` context does not reach it: Zed's default
keys (ctrl-alt-=, ctrl-alt--, ctrl-alt-0) are bound again in `PaseoSidebar`, and a keymap that
moves them must bind them in `PaseoSidebar` too. Like a dragged width, the new width lasts until
Pazedo quits. Covered by `test_revealing_the_open_workspace_expands_its_project` (2026-12-05).

cmd-shift-minus (`paseo_sidebar::CollapseAll`, bound as `cmd-_` in `PaseoSidebar` only)
collapses every project, or every status section when grouping by status; a selected workspace
hands the selection to its header. Verified 2026-11-16 in a dev build with the real key: all four
projects collapsed, and after cmd-g both status sections did. cmd-shift-= (`paseo_sidebar::ExpandAll`,
bound as `cmd-+` in `PaseoSidebar` only, so cmd-+ elsewhere still increases the font size)
expands them all again and keeps the selection in view. Verified 2026-11-17 in a dev build with
the real keys: cmd-shift-minus collapsed all four projects and cmd-shift-= expanded them, with
the selected project still selected.

That allows JetBrains-style toggles, where one key focuses a panel and, pressed in it, hides it.
In your `keymap.json` (Pazedo.app's is `~/.config/pazedo/keymap.json`):

```json
[
  {
    "context": "Workspace",
    "bindings": {
      "cmd-2": "multi_workspace::FocusWorkspaceSidebar",
      "cmd-3": "paseo_panel::ToggleFocus"
    }
  },
  { "context": "PaseoSidebar", "bindings": { "cmd-2": "multi_workspace::ToggleWorkspaceSidebar" } },
  { "context": "PaseoPanel", "bindings": { "cmd-3": "workspace::CloseActiveDock" } }
]
```

The first block needs the `Workspace` context: Zed binds cmd-1 to cmd-9 there
(`workspace::ActivatePane`), and a binding without a context loses to it. The sidebar is
outside the `Workspace` element, hence its own context. Verified 2026-11-15 in a dev build with
this keymap: cmd-2 focused the sidebar on the open workspace, the arrows moved, collapsed and
expanded, cmd-2 in the sidebar hid it, cmd-3 focused the panel and cmd-3 in it closed the dock.

### Project panel

Typing in the focused project panel finds an entry the same way: it selects the visible entry
(the expanded part of the tree) whose name matches best, shows the typed letters at the panel's
bottom, and leaves the tree as it is. Backspace takes a letter back and space types one (the
keymap's `ProjectPanel && type_ahead` entry unbinds trash and open while a search is on), enter
opens the match (`project_panel::OpenPermanent`: a file in a tab of its own, with the focus; a
folder opens or closes), escape ends the search, and moving the selection (arrows, a click) or
leaving the panel ends it. The code is in `crates/project_panel/src/type_to_find.rs`, hooked into
`project_panel.rs` in a few places. Verified 2026-11-16 in a dev build: "rea" selected
README.md, backspace shortened the search without trashing the file, and "ma" then enter opened
main.rs.

A click on a file selects it, and a click on the selected file (or a double click) opens it:
`"project_panel": { "open_files_on_click": "when_selected" }`, Pazedo's default; `"always"` opens
on every click, as in Zed. With `when_selected` a click on a folder (its arrow included) only
selects it too, and a double click opens or closes it; a click on the selected folder does
nothing, because the first click of a double click would otherwise toggle it back. The keys
(left, right, enter) and alt-double-click (open or close everything under it) work as before.
Verified 2026-11-16 in a dev build: a click on main.rs only selected it, the next click opened
it. Folders since 2026-11-30, covered by `test_folders_toggle_on_double_click`. Synthetic clicks
need a click state of 1 (`script/pazedo/click.swift` sets it), or apps see a click count of 0.

### Importing agent sessions

The Paseo panel's + menu has Import Agent Session… under New Terminal, and its empty state an
Import Agent Session button, as Paseo's apps have Import session. It opens a picker of the
provider sessions started outside Paseo (with the Claude or OpenCode CLI, for example) in the
open workspace's folder, most recently active first (`fetch_recent_provider_sessions_request`,
up to 100), each with its title or first prompt, its provider and how long ago it was active.
Typing filters them. Enter imports the session as an agent of the workspace
(`import_agent_request`) and opens its tab. Providers that could not list their sessions are named
in the picker's footer. Verified 2026-12-05 against the test daemon with `paseo_debug raw`: the
listing returned Claude and OpenCode sessions of `~/dev/pazedo-sandbox`, and importing one
answered `agent_resumed` with the new agent in the given workspace (archived afterwards). The
time formatting and the response decoding are unit-tested. Not verified in a dev build.

### Agent and terminal tabs

A right click on an agent tab in the Paseo panel adds Copy Agent ID and Rename… to Zed's tab
menu; a terminal tab gets Copy Terminal ID and Rename… (`Item::tab_extra_context_menu_actions`).
Zed's menu focuses the tab and dispatches the action to it, but a tab that is not the active one
is not rendered, so the action would only reach the window's root; these actions carry the id
and are handled app-wide (`cx.on_action`, registered by `paseo_ui::init`), Rename finding its tab
in the active window. Rename opens a small prompt and sends `update_agent_request {agentId,
name}` or `terminal.rename.request {terminalId, title}`. Tabs show the daemon's title first (a
renamed terminal keeps its name; otherwise it follows the shell's title), and the store applies
an accepted rename at once, since the daemon sends no update for a closed agent. An agent tab's
icon is its provider's: Claude, OpenAI (Codex) or OpenCode when the provider's id or label
contains "claude", "codex" or "opencode" (so "Claude (Work)" counts), else a sparkle. Verified
2026-11-16 in a dev build against the test daemon: Copy Agent ID and Copy Terminal ID (also from
an inactive tab) put the ids on the clipboard, and both renames showed in the tabs at once. The
icons are unit-tested only; the test daemon's agents are all `mock`.

A new agent starts in its provider's default mode as the daemon reports it (`defaultModeId`
in the providers snapshot; Claude's is Auto mode, Codex's Auto-review), sent as `modeId` when
the agent is created. Without it the daemon started Claude agents in Always Ask. Verified
2026-11-30 by the user in a dev build against the test daemon: a new Claude agent started in
Auto mode. Claude's default of `auto` was checked with `paseo provider ls` on both daemons.

### Context ring

An agent tab shows Zed's context ring next to the message box's model picker, with the context
window used, its size and the session cost on hover, as the Paseo app's context meter does. Both
read the agent's `lastUsage` (`contextWindowUsedTokens`, `contextWindowMaxTokens`,
`totalCostUsd`), which the daemon updates with every turn; the tab hands it to the thread as an
ACP usage update (`AcpThread::update_usage`) whenever it changes. Without a context window size
there is no ring. On the real daemon a running Claude agent reported 644k of 1M tokens and no
cost mid-turn. Verified 2026-11-16 in a dev build with a mock agent ("emit 50 agent stream
updates", which reports 50 of 128k tokens): the ring showed "Context 0% • 50 / 128k".

### Agent notifications

An agent tab is Zed's conversation view, so Zed's "agent finished" popup (upper right, per
`agent.notify_when_agent_waiting`) appears when the agent's thread goes idle while the tab is not
in view. The thread follows the agent's turns (`turn_started`, `turn_completed`,
`turn_canceled`, `turn_failed`), but a turn's end does not mean the agent stopped: a message that
interrupts a running agent cancels its turn and starts the next (both events arrive together), and
Claude ends its turn before taking a steered message or when it wakes up after background work.
So the thread goes idle only if no turn starts within a second (`TURN_END_GRACE`), and the end of
a turn that a newer turn replaced is ignored. A stop from the tab goes idle at once. A collapsed
project's dot in the sidebar counts only workspaces that need the user (unread, failed, waiting
for input), no longer running ones.

Verified 2026-11-21 in a dev build against the test daemon, with a `ten-second-stream` mock
agent's tab open and the window inactive: a message and two interrupting messages 3 s apart
(`paseo-test send --behavior interrupt`) showed one popup, a second after the last turn ended.
The build without the fix showed the popup right after the first interrupt. Not verified: Claude's
steered and background turns (the mock provider has neither; the behaviour is from Paseo's
`providers/claude/agent.ts`) and how quickly Stop goes idle.

### Slash commands and skills

An agent tab offers the agent's slash commands and skills in the message box's `/` completion,
as Paseo's message box does. When the tab opens, pazedo asks the daemon with
`list_commands_request {agentId}` (`{commands: [{name, description, argumentHint, kind}]}`) and
hands the list to the thread (`AcpThread::update_available_commands`), each as an ACP command
whose argument hint is its text input. Skills are offered as commands too, since Paseo runs both
from the message text; Zed's popup has no "Skill" badge. Picking one inserts `/name`, and sending
sends that text. The echo of a command that Paseo answers without a turn (the mock's `/mock`) has
only `clientMessageId`, not `messageId`, so pazedo now reads the sender's id from
`clientMessageId` first; before, such a message stayed "Waiting…" under the message box.

Verified 2026-11-21: `list_commands_request` for an idle Claude agent on the real daemon (read
only) returned 69 commands and skills, among them `compact` and `autocompact`. In a dev build
against the 0.16.2 test daemon, `/mo` in a mock agent's tab offered `mock` with its description;
picking it and sending `/mock handled-command` got "Mock command handled", and the message
settled. Not verified: the completion with a real Claude agent in a build (only mock agents run
on the test daemon), and whether the list changes during a session (pazedo fetches it once per
tab, as Paseo's app fetches it when the agent's panel shows).

### Background tasks

An agent tab shows the work its agent left running in the background (shells, monitors), as
Paseo 0.16's apps do: a bar above the message box, "2 Background Tasks", that expands to one row
per task with its description, its command, its kind and the time it started, and a Stop button
for the tasks Paseo can stop. The bar goes away when the list is empty.

- Daemons report it from 0.16, with the features `agentBackgroundWork` and
  `agentBackgroundWorkStop`. Only then does pazedo add `agent.background_work.update` to its
  session event subscription: the daemon rejects a subscription that names an event it does not
  know, so a 0.15 daemon would fail the whole sync. Without the features there is no bar.
- Agent snapshots carry `backgroundWork: {count}`. The store keeps each agent's list from
  `agent.background_work.update` events (each replaces the agent's list) and loads it with
  `agent.background_work.list.request` the first time a tab with a non-zero count renders. Stop
  sends `agent.background_work.stop.request {agentId, itemId, stopToken}`; the row says
  "Stopping…" until the next update removes the task, or shows Paseo's error.
- The bar is rendered by Zed's thread view through a hook, `agent_ui::ThreadComposerBar` (an
  upstream touch point, see README.md), so it sits with Zed's own bars above the message box.
- The "finished" notification is not held back while background work runs: a dev server can run
  for hours, and the user would never hear that the agent's turns ended.

Verified 2026-11-21 with the screenshot runner against the 0.16.2 test daemon
(`PAZEDO_SCREENSHOT_BACKGROUND_WORK=1` gives a mock agent two made-up tasks, since the mock
provider starts none): the collapsed bar showed "2 Background Tasks" above the message box, a
click expanded it to both rows with their commands and local start times and a Stop button only
on the stoppable one, and Stop sent the request to the daemon, which refused the made-up task
("Background work cannot be stopped"); the row showed that error. The dev build synced with the
extended event subscription against 0.16.2 without errors, and the 0.16.2 daemon accepted it.
The same day, with the user's approval, a Claude Haiku 5.5 agent on the 0.16.2 test daemon (in
`~/dev/pazedo-sandbox`, archived afterwards) ran `sleep 600` in the background. Its tab, in the
screenshot runner with nothing injected, showed "1 Background Task", expanded to "Sleep for 600
seconds in background", `sleep 600`, "Shell · since 12:07" and Stop. Stop ended the process;
the daemon's update removed the bar, the list request then returned no items, and the
workspace's sidebar row stopped showing as running. The dev build also synced read-only with the
user's 0.15.4 daemon without errors (no feature, so no extra subscription and no bar).

### Questions

An agent's questions (`question` permission requests, such as Claude's AskUserQuestion) show as
a form in the thread, like Paseo's question card: each question with its options as radio
buttons or checkboxes with their descriptions, an "Other" field where the question takes a typed
answer, and a text field for a question without options. Submit sends the answers keyed by each
question's header, as Paseo's app does (see "Creating agents and answering permissions" in
paseo-protocol.md); Decline and Cancel dismiss the question. Before this, questions were
Allow/Deny prompts whose Allow carried no answers, so Claude never got one.

- The form is Zed's own ACP elicitation card (`AcpThread::request_elicitation_with_id`), so no
  Zed code changed. Fields are named `question_00`, `question_00_text`, ... because Zed orders a
  form's fields by name.
- Options are never marked required: Zed preselects the first option of a required choice, and
  Paseo preselects nothing. A form submitted with a question unanswered comes back with the
  values kept and "Answer every question." A question with neither options nor `allowEmpty`
  marks its text field required, so Zed flags it in place.
- A question answered elsewhere (Paseo's app, another Pazedo) withdraws the form when
  `permission_resolved` arrives. A request whose `questions` don't parse stays an Allow/Deny prompt.
- Option previews (`preview`) and placeholders are not shown: Zed's form has no place for them.

Verified 2026-11-22 in the dev build against the 0.16.2 test daemon with the mock provider's
"emit synthetic questions" (two single-choice questions and a text one): the form showed all
three; Submit with the text empty marked it "is required"; choosing Desktop and Immediately and
typing "Users can switch" sent `answers: {surface: "Desktop", rollout: "Immediately", success:
"Users can switch"}` (seen in the daemon's `permission_resolved` with `paseo_debug watch`), and
the turn finished. Decline sent `deny` with "Dismissed by user". The same day a Claude Haiku 5.5 agent on the
test daemon (in `~/dev/pazedo-sandbox`) was asked to call AskUserQuestion with a single-choice
question with descriptions and a multiple-choice one. The form showed both, with the
descriptions and an "Other" field under each. Choosing Blue, then Monday and Wednesday with
"Friday" typed under Other, sent `answers: {Color: "Blue", Days: "Monday, Wednesday, Friday"}`,
and Claude replied with those answers keyed by the question texts.

### Commands in agent threads

A finished shell command is one line, the command's first line in code style, that expands to
the whole command (as raw input) and its output, as a finished thinking block collapses; while
it runs it is Zed's command card. Zed's card (the `execute` tool kind) cannot be collapsed and
never shows the output, so a finished command is sent as the `other` kind instead, which Zed
renders as a collapsible row; its `_meta` has `pazedo_icon: "terminal"`, for which the row keeps
the card's terminal icon instead of the generic tool icon (a change to `agent_ui`). Its chevron did not take clicks in
Pazedo (synthetic clicks reached a thinking block's chevron but never a tool call's; not
explained), so the whole header row of a collapsible tool call now toggles its output, as a
thinking block's header does (a change to `agent_ui`, see docs/pazedo/README.md). With Zed's
`"agent": { "expand_terminal_card": false }` running commands are collapsed rows too, so commands
open only on demand; `"thinking_display": "always_collapsed"` does the same for thinking blocks
(Zed's own setting, which Paseo threads follow). Verified
2026-11-16 in a dev build with a mock agent: replayed and new commands showed as one line, and a
click on the line showed the command and its output.

### Sending images

Images pasted or attached in an agent's message box go to Paseo with the message
(`send_agent_message_request`'s `images: [{data, mimeType}]`, base64), as the Paseo app sends
them, for any provider. Zed's message box only accepts images when the agent's prompt
capabilities include images, which Paseo sessions now advertise; before, a pasted image was
silently refused. Paseo's echo of the message has its text only and replaces the message in
the thread, so the session keeps the images it sent, by message id, and adds them back to the
echo (they are gone after reloading the agent; the daemon does not return them). Verified
2026-11-16 in a dev build with a mock agent: a pasted PNG showed as an Image chip, the daemon
accepted the message, and the chip stayed after the echo. The mock provider ignores images, so a
real agent seeing the image is not verified yet.

### Images in agent messages

Zed's agent view shows markdown images from absolute paths and `http(s)` URLs, not `file://`
URLs, which is what Paseo writes for a provider's images (see paseo-protocol.md), so they showed
as their alt text ("Image"). `paseo_ui::agent_images` rewrites those links in assistant messages,
live and replayed: to the file itself when it exists on this machine (a daemon on this Mac), else
to a copy in `<cache>/paseo-images`, which it reads through the daemon (`ReadFile`) and then
redraws the windows. Verified 2026-11-16 in a dev build with a mock agent on the test daemon
(the image rendered from its local file); the copy through the daemon was checked against the
real daemon with `paseo_debug raw` but has not run in a build against a daemon on another
machine.

### AI usage in the title bar

Every window's title bar shows the usage of the AI subscriptions on the right, as the Paseo app
does at the bottom of its sidebar: each account's icon (Claude, OpenAI for Codex, …), then for
each of its summary windows a meter, the percent left and the window's short label, e.g.
"✳ ▬ 71% 5h ▬ 59% wk ◎ ▬ 82% 5h ▬ 67% wk". Meters and percents turn orange or red with the
window's tone. A click opens every window with its reset time, the balances and details, which
daemon it came from and when, and Refresh (which skips the daemon's five-minute cache). The
usage comes from the daemon whose folders are on the window's machine, else the first daemon
with usage; each store reads it on connecting and every five minutes after
(`PaseoStore::read_usage`). Accounts without summary windows show only in the popover, and the
indicator is empty while no daemon reports usage. The code is `crates/paseo_ui/src/usage.rs`,
attached to each `TitleBar` through `TitleBar::add_item` (see docs/pazedo/README.md). Verified
2026-11-16 in a dev build against the test daemon: the title bar showed Claude and Codex, the
popover listed their windows, the Codex credits in red, "From My Mac", and Refresh
read them again.

### Several daemons

`daemons` lists several daemons; their workspaces are listed together (see "Grouping"). The
sidebar header says how many are connected: "Paseo" with a dot and "All online" (green), "2/3
online" (orange; red when none is connected or connecting), or with a single daemon its status
("Online", "Offline", …). Hovering it lists each daemon's status, and clicking it opens the Paseo
Daemons dialog. A daemon's problems (offline, a password needed, failed loading) show above the
workspaces, named after the daemon when there are several. The header's + adds a project with
Open Folder… or Clone from GitHub…, under an "On <daemon>" heading per daemon when there are
several (offline daemons greyed out). Verified 2026-11-16 in a dev build: "Online" with the test daemon, "All online"
with it and the dev box, "2/3 online" with an unreachable third daemon, and + → dev box opened
the dev box's folder picker. `endpoint` and `ssh` at the top level are shorthand for one more
daemon, listed first:

```json
"paseo": {
  "daemons": [
    { "endpoint": "100.64.0.1:6767" },
    { "name": "dev box", "endpoint": "100.64.0.2:6767", "ssh": "root@dev-box" }
  ]
}
```

### Adding and removing projects

Clone from GitHub… is a two-step picker. First the repository: an empty query lists your own
repositories and typed text searches GitHub, both through `gh` on the daemon's machine; a typed
`owner/repo` is offered over HTTPS and over SSH, and a typed clone URL as is (any host). Then the
folder to clone into: the folder of the last clone, then the folders holding the daemon's
projects, then the daemon's folder suggestions for a typed path; each row shows the final
checkout path. While the daemon clones (up to five minutes), a "Cloning owner/repo…" row with a
spinner sits at the top of the sidebar; afterwards the new project is selected, without
workspaces. A failure (the folder exists, `gh` is missing, git fails) shows the daemon's error.

A project's right-click menu has Remove Project…, which asks first and says how many workspaces
are archived with it; files on disk, worktrees included, stay. A project on several daemons is
removed from each.

Verified 2026-11-16 in a dev build against the test daemon (which has no `gh`, so the search
showed Paseo's "GitHub CLI (gh) is not installed" and the typed `octocat/Hello-World` was
cloned): the clone, the Cloning row and the error of a clone that failed, and removing a project
with a running agent (the agent was archived, the folder stayed) and one without workspaces.

The Paseo Daemons dialog (the gear in the sidebar header, `paseo: manage daemons` in the
command palette, or Add Daemon… when none is configured) lists the daemons of settings.json with
their connection status, and adds, edits (endpoint, name, SSH host) and removes them, writing
settings.json where each one is: the top-level shorthand or its `daemons` entry. It checks the
endpoint and SSH host before saving and refuses an endpoint another daemon has. Removing a
daemon also deletes its saved password. With `PAZEDO_PASEO_ENDPOINT` set it says that the
variable wins. Verified 2026-11-15 in a dev build: a duplicate endpoint was refused, a daemon was
added, edited and removed, and settings.json ended as it started.

`name` defaults to the daemon's host name; the dialog's Name field sets it. The top-level
shorthand takes a `name` too. Each daemon has its own `PaseoStore` and
`PaseoConnection`; `PaseoDaemons` keeps the list in step with the settings, keeping a daemon's
store (and connection) while its endpoint stays. Agent and terminal tabs hold their daemon's
store. A Zed workspace's panel shows the first daemon whose folders are on the workspace's
machine and that has a Paseo workspace for its folder. `PAZEDO_PASEO_ENDPOINT` replaces the whole
list with one daemon.

A daemon on the machine Pazedo runs on needs no `ssh`. For Pazedo on a laptop and a daemon on a
desktop Mac, the daemon is remote: its folders are on the desktop, so it needs
`"ssh": "me@desktop-mac"`; the app uploads its macOS remote server there. The desktop Mac
needs Remote Login (System Settings, General, Sharing) and the laptop's key in
`~/.ssh/authorized_keys`.

To try several daemons with a dev build without touching `~/.config/zed`, give it its own data
directory: write `<dir>/config/settings.json`, then start the bundle that `run-dev` made with
`open -n -a "$PWD/.pazedo-dev/PazedoDev.app" --env PAZEDO_USER_DATA_DIR=<dir> --env
ZED_BUILD_REMOTE_SERVER=false` (no `PAZEDO_PASEO_ENDPOINT`, which would replace the list).
Verified 2026-11-15 with the test daemon and the dev box side by side: both listed, a dev box
workspace opened over SSH and a local one in the same window, each panel showing its own
daemon's agents, and a new mock agent started from the local panel ran on the test daemon.

The Paseo sidebar only renders while Zed's AI features are enabled (`MultiWorkspace` hides the
sidebar when `disable_ai` is set or the agent is disabled).

Open a project other than this repository: a dev build that opens the Zed repo itself runs
rust-analyzer with `cargo run`'s environment and invalidates the build cache. Errors in the log
(`~/Library/Logs/Pazedo/Pazedo.log` for Pazedo.app, `logs/Pazedo.log` in a dev build's data
directory) about local model providers (LM Studio, Ollama, llama.cpp), a
missing Anthropic key or `canonicalizing "crates/grammars/src"` (the binary was not started
from the repo root) are expected.

## Testing UI work

Three layers, cheapest first. UI work that was only compiled, never looked at, is not done.

1. **gpui tests** (`cargo test -p paseo_ui`): real views on a fake platform with a deterministic
   scheduler and `FakeFs`, as Zed tests its own UI. Use them for behaviour: what a click does,
   what the store does with each daemon message. Example: selecting a Paseo workspace activates
   the Zed workspace for its directory.
2. **Off-screen screenshots** (`cargo run -p paseo_ui --example sidebar_screenshots --features
   test-support`): renders the sidebar in a real Zed window (title bar, workspace, sidebar) with
   gpui's `VisualTestAppContext`, the same machinery as Zed's `zed-visual-test-runner`: real
   Metal rendering into a texture, no visible window, no Screen Recording permission, nothing
   on the user's screen. The store is fed scripted fixtures, one scenario per state
   (connected with every workspace and agent status, disconnected, not configured, sync
   error). PNGs go to `target/pazedo-screenshots/`. Add a scenario for every new visual state
   and look at the images. Verified 2026-11-14; it caught message banners that did not wrap.
   No baselines are compared yet.
   With `PAZEDO_PASEO_ENDPOINT=127.0.0.1:6868 PAZEDO_SCREENSHOT_AGENT=<agent id>` (or `new`)
   it also opens that agent's session from the live test daemon in a tab and captures it
   (`agent-session.png`); `PAZEDO_SCREENSHOT_SEND="text"` focuses the message box (opening the
   tab off screen leaves the focus elsewhere; before 2026-12-15 the runner did not, and the text
   went nowhere), types and sends a message (`agent-session-sent.png`), and `PAZEDO_SCREENSHOT_CLICK=x,y` clicks a point in window
   coordinates, e.g. a permission button (`agent-session-clicked.png`), and
   `PAZEDO_SCREENSHOT_EXTERNAL_SEND="text"` sends a message as another client would
   (`agent-session-external.png`). Real socket I/O runs
   while the deterministic scheduler is pumped, so this works with the screen locked. With
   `new`, set `PAZEDO_AGENT_PROVIDER=mock` (and a mock model) or a real agent is created.
   `PAZEDO_SCREENSHOT_TERMINAL=<terminal id>` (or `new`) attaches to a terminal of the
   sandbox's newest workspace instead, types `PAZEDO_SCREENSHOT_TYPE` (default
   `echo pazedo-$((6*7))`) and Enter, and prints the terminal's text
   (`terminal-session.png`, `terminal-typed.png`); `sidebar` only clicks
   `PAZEDO_SCREENSHOT_CLICK` (`terminal-sidebar.png`).
3. **The real app** against the test daemon (`script/pazedo/run-dev`, then
   `script/pazedo/screenshot`): for what fixtures cannot show, such as the live connection,
   updates arriving, and opening real directories. Needs the window in front (see below).

## Driving the running app

`script/pazedo/ui` raises the dev build and sends input (Accessibility permission for
Terminal.app, granted 2026-11-14):

```sh
script/pazedo/ui click 120 95      # coordinates as seen in a script/pazedo/screenshot image
script/pazedo/ui key 53            # a macOS key code (53 is Escape, 36 is Return)
script/pazedo/ui type "some text"  # types into the focused field
script/pazedo/ui move 200 92       # hover only, e.g. to reveal a row's + button
script/pazedo/ui right-click 100 488  # move there first: a context menu opens only on a hovered row
script/pazedo/ui scroll 200 600 -5 # scroll lines at a point; negative scrolls down
script/pazedo/ui frame             # window position and size in points
```

The scripts raise the window only when it is not already in front: raising an app that is in
front re-activates it, which closes any open popover menu. Clicks are real CoreGraphics mouse
events (`click.swift`). System Events' `click at` does
nothing in Zed because it goes through the accessibility tree, which gpui windows do not expose.
Verified 2026-11-14 against the test daemon: a mock agent started with `paseo-test run`
appeared in the running app with a spinner without a restart, and clicking its workspace row
opened `~/dev/pazedo-sandbox` (title bar, branch and project panel switched). The dev window
comes to the front whenever these scripts run.

The test daemon is a child of whichever shell started it. When the real daemon restarts, agent
shells die with it, and so does a test daemon started from one; start it again with the
command above.

## Screenshots of the running app

Agents on this machine can check the real app on screen:

```sh
script/pazedo/screenshot                      # newest target/*/zed -> /tmp/pazedo-screenshot.png
script/pazedo/screenshot -p <pid> -o out.png
```

It captures one window by id (`screencapture -l`, id found by `window_id.swift`), so windows
covering Zed don't matter and the rest of the screen is not captured. Zed also owns invisible
helper windows, so the script picks the largest on-screen one.

gpui does not redraw a window that is fully covered by other windows (it tracks
`NSWindowOcclusionState`), so `screencapture -l` of a covered window returns the last frame
drawn, which can be minutes old. Verified 2026-11-14: two captures 20 s apart were
byte-identical while the window sat behind Terminal, although the Paseo data had changed. The
script therefore raises the window with System Events first and warns when it cannot. macOS 14+
refuses `NSRunningApplication.activate` from another process, and `open` did not bring the
dev build to the front either.

Permission: macOS grants Screen Recording to the *responsible* app of a process. Agents run
under the Paseo daemon, and the daemon was started with `paseo daemon start` from Terminal.app,
so Terminal.app is the app that needs the permission (granted in System Settings › Privacy &
Security › Screen & System Audio Recording; Paseo.app is in the list too). After changing the
permission, restart the daemon from Terminal. Raising and clicking windows (System Events) also
needs Terminal.app in Privacy & Security › Accessibility. If the daemon is started another way,
`screencapture` fails with `could not create image from display`.

## Paseo test daemon

The real Paseo daemon (home `~/.paseo`, listening on the Tailscale address, port 6767) runs the
owner's actual agents, including the ones developing this fork. Never point tests or
experiments at it. Use the isolated test daemon instead:

| | Real daemon | Test daemon |
| --- | --- | --- |
| Home | `~/.paseo` | `~/.paseo-pazedo-test` |
| Listen | `100.64.0.1:6767` | `127.0.0.1:6868` (loopback only) |
| Mode | production | development (enables the `mock` providers) |
| Test project | — | `~/dev/pazedo-sandbox` (throwaway git repo) |

Always use `script/pazedo/paseo-test` instead of `paseo` for the test daemon. It:

- clears every `PASEO_*` variable first. Agents running under Paseo inherit `PASEO_HOME`,
  `PASEO_AGENT_ID` and similar, which would otherwise point the CLI at the real daemon or make
  commands default to the calling agent's workspace;
- passes `--home ~/.paseo-pazedo-test`;
- runs the CLI with `PASEO_NODE_ENV=development`. The bundled `paseo` launcher
  (`/Applications/Paseo.app/Contents/Resources/bin/paseo`) hard-codes `production`, and the
  daemon only registers its dev providers (`mock`, `mock-slow`) when the variable is
  `development`. Setting the variable around `paseo` has no effect, and `paseo daemon start`
  does not pass it to the worker either, so use `daemon run`.

Start it (once per boot; it keeps running after the shell exits):

```sh
script/pazedo/paseo-test daemon config set daemon.listen 127.0.0.1:6868   # first time only
script/pazedo/paseo-test daemon config set daemon.relay.enabled false    # first time only
(cd ~/.paseo-pazedo-test && nohup ~/dev/pazedo/script/pazedo/paseo-test daemon run \
  > ~/.paseo-pazedo-test/foreground.log 2>&1 < /dev/null &)
script/pazedo/paseo-test daemon status
script/pazedo/paseo-test provider ls      # should list mock and mock-slow
```

To run the test daemon on a newer Paseo than the installed `/Applications/Paseo.app` (which
also runs the real daemon and must not be upgraded or restarted for this), unpack the release's
`Paseo-<version>-arm64.zip` from GitHub somewhere else and point `PASEO_APP` at it when starting
the daemon; the CLI commands below work against it without `PASEO_APP`. From 2026-11-22 the
test daemon ran 0.17.3 this way, from `~/dev/research/paseo-app-0.17.3/Paseo.app` (0.16.2 from
2026-11-21). From 2026-11-29 it ran 0.18.1 from the installed `/Applications/Paseo.app`
(started as above, without `PASEO_APP`), from 2026-12-05 0.19.2 from
`~/dev/research/paseo-app-0.19.2/Paseo.app`, and since 2026-12-15 it runs 0.21.4 from
`~/dev/research/paseo-app-0.21.4/Paseo.app` (the installed app is still 0.18.1). Its home before
each upgrade is backed up in `~/.paseo-pazedo-test-0.15.4-backup`,
`~/.paseo-pazedo-test-0.16.2-backup`, `~/.paseo-pazedo-test-0.17.3-backup`,
`~/.paseo-pazedo-test-0.18.1-backup` and `~/.paseo-pazedo-test-0.19.2-backup`. Since 0.20 the
daemon refuses Claude agents when the machine's Claude Code is older than 2.1.326 (this Mac has
2.1.323), so test with the `mock` provider:

```sh
(cd ~/.paseo-pazedo-test && PASEO_APP=~/dev/research/paseo-app-0.21.4/Paseo.app \
  nohup ~/dev/pazedo/script/pazedo/paseo-test daemon run \
  > ~/.paseo-pazedo-test/foreground.log 2>&1 < /dev/null &)
```

Use it:

```sh
script/pazedo/paseo-test run --no-wait --provider mock/ten-second-stream \
  --cwd ~/dev/pazedo-sandbox --title "mock smoke" "say hello"
script/pazedo/paseo-test ls
script/pazedo/paseo-test logs <agent-id>
script/pazedo/paseo-test daemon stop
```

The `mock` provider ("Mock Load Test") streams a realistic synthetic agent turn (text,
thinking, Read/Search tool calls) for a model-dependent duration: `ten-second-stream`,
`one-minute-stream`, `bursty-stream` (uneven bursts, for streaming smoothness),
`five-minute-stream` (default), `thirty-minute-stream`. `mock-slow` hangs during model
discovery, to test loading and timeout UI. Verified on 2026-11-14 with Paseo 0.15.4: a
`ten-second-stream` agent went from `running` to `idle` and its timeline was readable with
`logs`; the real daemon's PID and agent list were unchanged.

Use only the mock providers on the test daemon. The real providers would use the owner's
accounts, and OpenCode in particular is shared: both daemons log
`Using existing OpenCode v2 server http://127.0.0.1:49374`, which is the owner's own
`opencode serve --service` running under launchd. OpenCode sessions started from the test
daemon would appear in the owner's real OpenCode.

### Checking `paseo_client` against the test daemon

```sh
cargo test -p paseo_client                                   # unit and fake-daemon tests
cargo test -p paseo_client --test live_daemon_tests -- --ignored   # needs the test daemon
cargo run -p paseo_client --example paseo_debug -- workspaces
cargo run -p paseo_client --example paseo_debug -- agents
cargo run -p paseo_client --example paseo_debug -- watch 30          # live updates
cargo run -p paseo_client --example paseo_debug -- timeline <agent-id> 30
```

`paseo_debug` defaults to `127.0.0.1:6868`; `--endpoint` overrides it. While `watch` runs,
start a mock agent with `script/pazedo/paseo-test run ...` to see the updates arrive.

`paseo_client` takes its timer from `ConnectOptions::sleep`: Zed's clippy configuration bans
`smol::Timer` because gpui tests need gpui's deterministic executor. Code in Zed passes
`BackgroundExecutor::timer`; tests and the example pass `fake_daemon::smol_sleep()`.

Findings about the daemon from the installed bundle (Paseo 0.15.4, read from
`app.asar`, not from source):

- `daemon.listen` (or `PASEO_LISTEN`) accepts `host:port`, `/path/to/socket` or
  `unix:///path/to/socket`; the default is `127.0.0.1:6767`.
- `PASEO_PASSWORD` or `paseo daemon set-password` enables a password; the test daemon has none.
  To try one, add `"auth": {"password": "<bcrypt hash>"}` to `daemon` in
  `~/.paseo-pazedo-test/config.json` (`htpasswd -bnBC 12 "" <password>` makes one; change its
  `$2y$` prefix to `$2b$`) and restart the test daemon; remove it afterwards.
