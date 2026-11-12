# Contributing

## Requirements

- Node: version from `.nvmrc` (`lts/krypton`)
- Rust: stable, 1.85 or newer
- Xcode Command Line Tools (`xcode-select --install`)

## Scripts

- `npm run dev` - runs the app with hot reload (`tauri dev`)
- `npm run vite:dev` - frontend only, in a browser, with the dev mock
- `npm run build` - release build: `.app` and `.dmg` in `src-tauri/target/release/bundle/`, signed ad hoc (`signingIdentity: "-"`) so notifications work
- `npm run install:app` - builds the last commit (HEAD) in a temporary worktree, so uncommitted changes never break or leak into it, then installs only the `.app` into `/Applications` (stops a running instance first, replaces the old bundle, opens the new one and deletes the bundle from the build directory)
- `npm run typecheck` - TypeScript check
- `npm test` - frontend tests (Vitest)
- `npm run test:e2e` - frontend in headless Chromium against the dev mock (Playwright); run `npx playwright install chromium` once
- `npm run test:rust` - backend tests (cargo)
- `npm run format` / `npm run format:check` - Prettier and `cargo fmt`
- `npm run ci` - everything CI runs: format check, typecheck and the three test suites; also the husky pre-push hook

If the `.dmg` step hangs on a Finder AppleScript timeout (no GUI session), run the build with `CI=true`, which skips the Finder layout.

## Architecture

Backend (`src-tauri/src/`):

- `model.rs` - shared types: settings, repo status, events, persisted state. Serialized as camelCase for the frontend.
- `discovery.rs` - walks the workspaces and finds repositories. Skips `tmp`, `node_modules` and hidden directories, never follows symlinks below the workspace root and never descends into a repository.
- `git.rs` - thin wrapper around the `git` binary: fetch, remote tags, current refs, latest remote commit, local HEAD with ahead/behind, untracked files, unpushed commits and the on-demand pull. Every call has a timeout and runs with a non-interactive `GIT_SSH_COMMAND` (see "How checking works").
- `errors.rs` - classifies failed git network calls by stderr into `vpn`, `sshKey` or `other`. `monitor.rs` adds the host of the failing remote (`ssh::remote_host`: SSH host or alias, or the URL host for HTTPS), so the list says which host is unreachable.
- `diff.rs` - compares two ref maps and turns the difference into events (new commits, force push, new or deleted branch, new, deleted or moved tag) and notification text.
- `monitor.rs` - one check cycle: discovery minus the ignored repositories, fetch grouped by SSH host (up to 4 groups at a time, one retry of VPN-like failures), local reads right after each fetch, diff against the persisted state, notifications, snapshot for the UI.
- `store.rs` - reads and writes `settings.json` and `state.json` atomically and sanitizes loaded settings.
- `ssh.rs` - read-only "SSH keys" report: finds the SSH host (or `~/.ssh/config` alias) of every repository remote, resolves it with `ssh -G` (prints the config, never connects), lists agent keys with `ssh-add -l` and fingerprints identity files with `ssh-keygen -lf` on their `.pub` files. Private keys are only checked for existence, never read. Every command has a 5 s timeout. When no `IdentityFile` is configured, `ssh -G` lists ssh's built-in defaults (`~/.ssh/id_rsa`, `id_ed25519` and so on); they are marked `isDefault` and the view hides the missing ones, while a missing file the user configured stays red.
- `ssh::first_keys` gives the repository details the key ssh offers first for each host, from the same data as the report and without connecting anywhere.
- `links.rs` - GitHub pages of events and the page a notification opens.
- `notifications.rs` - macOS notifications that report a click.
- `visibility.rs` - private or public, and the web page of GitHub remotes (see "Private label").
- `sounds.rs` - the macOS system sound chosen in Settings, played with `afplay` at the chosen volume; one check plays it once, whatever the kinds of events.
- `tray.rs` - menu bar icon, its menu, the popover window position and its width mode.
- `uninstall.rs` - the list of files the app leaves on the disk and their removal (see "Uninstall").
- `lib.rs` - Tauri setup: commands, timer, single instance, autostart, snapshot events.

Frontend (`src/`, vanilla TypeScript):

- `main.ts` - app state, routing (`#/` repositories, `#/events` events, `#/ssh` SSH keys, `#/settings`), serialized settings saves (`save-queue.ts`), scroll restore.
- `api.ts` - typed backend interface; real Tauri commands, or the mock in a plain browser.
- `views/list.ts`, `views/events.ts`, `views/ssh.ts`, `views/settings.ts` - the views, with the shared title bar in `views/header.ts` and the event text in `views/event-text.ts`; `list-model.ts`, `tree-model.ts`, `events-model.ts`, `ssh-model.ts` and `settings-model.ts` hold their pure logic (`tree-model.ts` groups repositories by folder for the tree view); `list-prefs.ts` remembers the list or tree choice, the sort order and the hidden event types in `localStorage`; the SSH keys view opens from the key button in the topbar (`topbar.ts`).
- `topbar.ts` - the top bar: app icon, title, refresh and the home, events, SSH keys and settings buttons. Their text labels appear only in the wide window mode (a CSS media query).
- `i18n.ts` (UI strings, English only), `format.ts`, `shortcuts.ts`, `dom.ts`, `icons.ts` - helpers.

## How checking works

For each repository with a remote the app runs `git fetch --all --prune --no-tags`. This updates the remote-tracking refs inside `.git` only; the working tree, index and local branches are never changed. Tags are never fetched (`--no-tags` overrides auto-follow and any `remote.<name>.tagOpt`): they are read with `git ls-remote --tags --refs <remote>` and kept in memory as `refs/remote-tags/<remote>/<tag>`, so nothing is written for them at all. The first cycle only records a baseline, later cycles report differences.

SSH runs with `BatchMode=yes` (never asks for a password or passphrase), `ConnectTimeout=10`, `ServerAliveInterval=15` and `ServerAliveCountMax=2`. Some hosts (often internal GitLab servers behind a VPN) drop TCP connects when several SSH connections open at once, which looked like "VPN not connected". So the app:

- shares one SSH connection per host: `ControlMaster=auto`, `ControlPersist=60`, `ControlPath=/tmp/git-events-monitor-<uid>/%n-%r-%p`. The name uses the alias on purpose: `%C` hashes the resolved `HostName`, so two aliases of one host (two GitHub accounts) would reuse the first login and get "Repository not found". The directory is created with mode 0700 and used only when it is a real directory owned by the user and closed to others; otherwise ssh runs without sharing. It lives in `/tmp` because a Unix socket path must stay under 104 bytes (a path under `~/Library` is too long). Sockets expire 60 s after the last use;
- groups repositories by the SSH host of their first remote (`ssh::ssh_host_of`): repositories of one host are fetched one after another, up to 4 groups run in parallel; HTTPS, local and remote-less repositories each form their own group;
- retries a fetch once, after 2 s, when it failed with the `vpn` kind.

## Ignored repositories

`Settings::ignored_repos` holds full paths. `Monitor::run_cycle` removes them right after discovery, so they are never fetched, and the cleanup of undiscovered repositories drops their persisted state. Restoring one therefore starts from a new baseline, with no notifications about what happened in between.

Saving the list removes the repository from the current snapshot at once and starts a check. `run_check` filters its result again, so a cycle that was already running cannot bring the repository back. A repository that is moved or renamed has a new path and shows up again.

## Links

`visibility::github_web_url` gives the web page of a github.com remote and `links.rs` builds the page of each event when it is created, stored in `RepoEvent::url`. A notification carries the page of its most important event (`links::notification_url`), and `notifications.rs` waits for a click on it, which the Tauri notification plugin does not report on macOS. Links and clicked notifications open through `open_github_page`, which refuses anything outside `https://github.com/`. Other hosts get no links.

## Private label

`visibility.rs` runs an anonymous `git ls-remote` on the public HTTPS address of github.com remotes, once a day per repository and only after a successful fetch. A public repository answers, a private one asks to log in. It needs no token and ignores the user's git config, so a credential helper or `url.insteadOf` cannot change the answer. Other hosts get no label.

## Pull

The Pull button is the only thing that changes a working tree. `git::pull` runs `git pull --ff-only --no-rebase --no-tags --no-autostash` in one repository, so anything but a fast-forward fails and leaves the repository as it was. `pull_repo` takes the state lock first, which keeps it from racing a running check.

## Push

`git::push` runs `git push --no-follow-tags` for the current branch and never forces. The button appears only when the branch is ahead and has nothing to fetch. `push_repo` records the new position of the remote-tracking branch, so the next check does not report the user's own push as a remote change. It does not take the state lock, because a pre-push hook can run for minutes.

## Data and Uninstall

`uninstall::targets` lists everything the app leaves on the disk: the `.app` bundle, its data, preferences, caches, WebKit storage, LaunchAgent and sockets. The Data section of Settings shows the ones that exist (`get_locations`), with the home folder shortened to `~`. `reveal_location` runs `open -R` only for a path from that list and refuses any other.

`uninstall_app` works only in the installed bundle of a release build. It asks in a native dialog attached to the window (Cancel is the default button), gathers the locations in one folder named `Git Events Monitor YYYY-MM-DD` and moves that folder to the Trash (`trash` crate, `NSFileManager`, so no Automation prompt). A location on another volume goes to the Trash on its own. The app then quits, and a detached script removes what a quitting WebView wrote back.

`GIT_EVENTS_MONITOR_DATA_DIR` (an absolute path) moves settings and state to another folder. Such a run is isolated: it lists and uninstalls only the bundle and that folder, and never changes the login item or the preferences of the real install.

## Testing

Tauri has no WebDriver on macOS, so no test drives the real window. Three suites cover the app instead:

- `npm test` - models and formatting (Vitest),
- `npm run test:e2e` - the whole frontend in headless Chromium with the dev mock as the backend: top bar and version on every page, the Data, Uninstall and About sections, the refresh button, the Tab key,
- `npm run test:rust` - the backend, with temporary directories and fixture repositories, never the real ones.

The native confirmation dialog and the move to the Trash in the installed app are checked by hand.

## Window

The rounded corners are drawn by CSS (`.app`) on a transparent window, and a transparent window on macOS requires `macOSPrivateApi` in `tauri.conf.json` together with the `macos-private-api` feature of the `tauri` crate.

## Dev mock

In a plain browser (`npm run vite:dev`) the frontend loads `src/dev-mock.ts` instead of the Tauri backend. Query parameters: `?mock=empty` (no workspaces), `?mock=checking` (before the first check). The mock is not part of production builds. It puts itself on `window.mockBackend` for the browser tests.

## Scan example

Runs discovery and one check cycle for a workspace without starting the app (no tray, no LaunchAgent, no notifications):

```sh
cargo run --manifest-path src-tauri/Cargo.toml --example scan -- /path/to/workspace
```

It prints one line per repository (relative path, `ok` / `no-remote` / `error:<kind>`, latest remote branch and its Unix timestamp) and a totals line. It runs `git fetch` and `git ls-remote` in the repositories it finds.

## SSH report example

Prints the SSH keys report for a workspace without starting the app:

```sh
cargo run --manifest-path src-tauri/Cargo.toml --example ssh_report -- /path/to/workspace
```

It reads remotes with `git remote`, then runs `ssh -G`, `ssh-add -l` and `ssh-keygen -lf` on public keys. It never fetches, never connects to a host and prints only paths and fingerprints.

## Data files

Settings and state live in `~/Library/Application Support/com.piecioshka.git-events-monitor`:

- `settings.json` - workspaces, ignored repositories, interval, switches, window size, color theme, sounds
- `state.json` - last known refs, events, last fetch time and private or public status per repository
