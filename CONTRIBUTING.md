# Contributing

## Requirements

- Node: version from `.nvmrc` (`lts/krypton`)
- Rust: stable, 1.85 or newer
- Xcode Command Line Tools (`xcode-select --install`)

## Scripts

- `npm run dev` - runs the app with hot reload (`tauri dev`)
- `npm run vite:dev` - frontend only, in a browser, with the dev mock
- `npm run build` - release build: `.app` and `.dmg` in `src-tauri/target/release/bundle/`, signed ad hoc (`signingIdentity: "-"`) so notifications work
- `npm run install:app` - builds the last commit (HEAD) in a temporary worktree, so uncommitted changes never break or leak into it, then installs it into `/Applications` (stops a running instance first, replaces the old bundle)
- `npm run typecheck` - TypeScript check
- `npm test` - frontend tests (Vitest)
- `npm run test:rust` - backend tests (cargo)
- `npm run format` / `npm run format:check` - Prettier and `cargo fmt`
- `npm run ci` - everything CI runs: format check, typecheck, both test suites; also the husky pre-push hook

If the `.dmg` step hangs on a Finder AppleScript timeout (no GUI session), run the build with `CI=true`, which skips the Finder layout.

## Architecture

Backend (`src-tauri/src/`):

- `model.rs` - shared types: settings, repo status, events, persisted state. Serialized as camelCase for the frontend.
- `discovery.rs` - walks the workspaces and finds repositories. Skips `tmp`, `node_modules` and hidden directories, never follows symlinks below the workspace root and never descends into a repository.
- `git.rs` - thin wrapper around the `git` binary: fetch, remote tags, current refs, latest remote commit, local HEAD with ahead/behind. Every call has a timeout and runs with a non-interactive `GIT_SSH_COMMAND` (see "How checking works").
- `errors.rs` - classifies failed git network calls by stderr into `vpn`, `sshKey` or `other`. `monitor.rs` adds the host of the failing remote (`ssh::remote_host`: SSH host or alias, or the URL host for HTTPS), so the list says which host is unreachable.
- `diff.rs` - compares two ref maps and turns the difference into events (new commits, force push, new or deleted branch, new, deleted or moved tag) and notification text.
- `github.rs` - GitHub Events API for repositories on github.com: `github_repo_of`, mapping of event types, conditional requests through the system `curl` (token on stdin).
- `keychain.rs` - the GitHub token in the macOS Keychain, through `/usr/bin/security` (token on stdin).
- `monitor.rs` - one check cycle: discovery, fetch grouped by SSH host (up to 4 groups at a time, one retry of VPN-like failures), diff against the persisted state, notifications, snapshot for the UI.
- `store.rs` - reads and writes `settings.json` and `state.json` atomically and sanitizes loaded settings.
- `ssh.rs` - read-only "SSH keys" report: finds the SSH host (or `~/.ssh/config` alias) of every repository remote, resolves it with `ssh -G` (prints the config, never connects), lists agent keys with `ssh-add -l` and fingerprints identity files with `ssh-keygen -lf` on their `.pub` files. Private keys are only checked for existence, never read. Every command has a 5 s timeout. When no `IdentityFile` is configured, `ssh -G` lists ssh's built-in defaults (`~/.ssh/id_rsa`, `id_ed25519` and so on); they are marked `isDefault` and the view hides the missing ones, while a missing file the user configured stays red.
- `tray.rs` - menu bar icon, its menu and the popover window position.
- `lib.rs` - Tauri setup: commands, timer, single instance, autostart, snapshot events.

Frontend (`src/`, vanilla TypeScript):

- `main.ts` - app state, routing (`#/` repositories, `#/ssh` SSH keys, `#/settings`), serialized settings saves (`save-queue.ts`), scroll restore.
- `api.ts` - typed backend interface; real Tauri commands, or the mock in a plain browser.
- `views/list.ts`, `views/events.ts`, `views/ssh.ts`, `views/settings.ts` - the views; `list-model.ts`, `tree-model.ts`, `events-model.ts`, `ssh-model.ts` and `settings-model.ts` hold their pure logic (`tree-model.ts` groups repositories by folder for the tree view); `list-prefs.ts` remembers the list or tree choice and the sort order in `localStorage`; the SSH keys view opens from the key button in the topbar (`topbar.ts`).
- `topbar.ts` - the top bar: title, check now and settings. Language and theme are switched only in Settings.
- `i18n.ts`, `format.ts`, `theme.ts`, `shortcuts.ts`, `dom.ts`, `icons.ts` - helpers.

## How checking works

For each repository with a remote the app runs `git fetch --all --prune --no-tags`. This updates the remote-tracking refs inside `.git` only; the working tree, index and local branches are never changed. Tags are never fetched (`--no-tags` overrides auto-follow and any `remote.<name>.tagOpt`): they are read with `git ls-remote --tags --refs <remote>` and kept in memory as `refs/remote-tags/<remote>/<tag>`, so nothing is written for them at all. The first cycle only records a baseline, later cycles report differences.

SSH runs with `BatchMode=yes` (never asks for a password or passphrase), `ConnectTimeout=10`, `ServerAliveInterval=15` and `ServerAliveCountMax=2`. Some hosts (often internal GitLab servers behind a VPN) drop TCP connects when several SSH connections open at once, which looked like "VPN not connected". So the app:

- shares one SSH connection per host: `ControlMaster=auto`, `ControlPersist=60`, `ControlPath=/tmp/git-events-monitor-<uid>/%C`. The directory is created with mode 0700 and used only when it is a real directory owned by the user and closed to others; otherwise ssh runs without sharing. It lives in `/tmp` because a Unix socket path must stay under 104 bytes (a path under `~/Library` is too long). Sockets expire 60 s after the last use;
- groups repositories by the SSH host of their first remote (`ssh::ssh_host_of`): repositories of one host are fetched one after another, up to 4 groups run in parallel; HTTPS, local and remote-less repositories each form their own group;
- retries a fetch once, after 2 s, when it failed with the `vpn` kind.

## GitHub events

After the git pass, if the Keychain holds a token, `github::poll` asks `GET /repos/{owner}/{repo}/events` once per github.com repository, one repository at a time, with the stored `ETag` (a 304 does not count against the rate limit). `PushEvent`, `CreateEvent` and `DeleteEvent` are ignored because the ref diff already reports them. The first answer only records a baseline. These events never go through `Notifier`. A 401, a rate limit or no connection ends the pass and is shown in Settings (`Snapshot::github_issue`); any other failure skips that one repository. `cargo test --lib -- --ignored keychain` checks the real Keychain with a throwaway item.

## Dev mock

In a plain browser (`npm run vite:dev`) the frontend loads `src/dev-mock.ts` instead of the Tauri backend. Query parameters: `?mock=empty` (no workspaces), `?mock=checking` (before the first check). The mock is not part of production builds.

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

- `settings.json` - workspaces, interval, switches, language, theme
- `state.json` - last known refs, events, last fetch time and GitHub cursor (`githubLastEventId`, `githubEtag`) per repository
