# Git Events Monitor 🛰️

<!-- prettier-ignore-start -->
[![CI](https://github.com/piecioshka/git-events-monitor/actions/workflows/ci.yml/badge.svg)](https://github.com/piecioshka/git-events-monitor/actions/workflows/ci.yml)
![macOS](https://img.shields.io/badge/platform-macOS-111827)
![Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB)
[![License: MIT](https://img.shields.io/badge/license-MIT-f59e0b)](https://piecioshka.mit-license.org)
<!-- prettier-ignore-end -->

> Know the moment your remotes move. Fetch only, never pull.

![Git Events Monitor](screenshots/hero.png)

You clone dozens of repositories into one folder: a client project, its infrastructure, a few forks, docs. Teammates push all day, and you find out only when you open the right one. Git Events Monitor sits in the macOS menu bar, quietly runs `git fetch` across every repository it finds under your folders, and tells you what changed: new commits, force pushes, new branches, moved tags.

It never pulls, merges, or checks anything out. Your working trees and local branches stay exactly as you left them.

## Features ✨

- 🔔 Native macOS notification when a remote moves _(new commits, force push, new or deleted branch, new, moved or deleted tag; one notification per repository)_
- 📂 Finds every repository in the folders you pick, however deep _(skips `node_modules` and `tmp`, add as many workspaces as you like)_
- 🛡️ Fetch only, never pull _(your files, local branches and local tags are never touched)_
- 🔌 Tells you why a repository is unreachable _(VPN not connected vs. missing SSH key, shown in red without notification spam)_
- 🔑 Shows which SSH key git will use for every SSH host _(identity files, agent keys and an IdentitiesOnly warning, read-only)_
- 🗂️ One glance per repository _(latest remote commit with author and date, your branch ahead/behind, unpushed commits and untracked files)_
- ⏱️ Checks every 5 minutes in the background _(1 to 120 minutes, or only when you press refresh)_
- 🪶 Lightweight _(about 12 MB, built with Tauri and Rust, no Electron)_
- 📜 One feed of every event from all your repositories _(grouped by day, color-coded, filterable by event type)_
- 🐙 GitHub activity in the same feed _(pull requests, reviews, issues, comments, releases, discussions, forks, stars, collaborators and wiki for repositories on github.com; optional, needs a personal access token kept in the macOS Keychain)_
- 🌳 List or folder tree, sorted your way _(problems first, newest commit, name, or most commits to pull)_
- 🔎 Instant filter and keyboard shortcuts _(`⌘K` or `/` to search, `?` for the cheat sheet)_
- 🌓 Light and dark theme, English and Polish
- 🚀 Starts at login, lives in the menu bar _(both optional)_

## Screenshots 📸

| Details of a repository | Settings |
| --- | --- |
| ![Repository details](screenshots/details-light.png) | ![Settings](screenshots/settings-dark.png) |
| **Polish interface** | **Keyboard shortcuts** |
| ![Polish interface](screenshots/list-pl-dark.png) | ![Cheat sheet](screenshots/cheatsheet-light.png) |
| **SSH keys** | **Tree view** |
| ![SSH keys](screenshots/ssh-light.png) | ![Tree view](screenshots/tree-light.png) |
| **Events** | **Dark theme** |
| ![Events](screenshots/events-light.png) | ![Dark theme](screenshots/list-dark.png) |

## How it works 🔍

1. You add one or more workspace folders.
2. Every few minutes the app walks them, finds Git repositories and runs `git fetch --all --prune --no-tags` in each (repositories on the same host one after another over one shared SSH connection, never asking for passwords).
3. Remote tags are read with `git ls-remote`, so nothing is written to your local tags.
4. It compares the remote branches and tags with the previous check and turns the difference into events and notifications.
5. If you saved a GitHub token, it also reads the GitHub Events API for repositories on github.com. Those events appear in the Events tab only and never raise a notification.

## Install 📦

Requires macOS. Build from source with one command:

```sh
npm install
npm run install:app
```

This builds the app and copies it to `/Applications`. Details are in [CONTRIBUTING.md](CONTRIBUTING.md).

## Contributing 🤝

Development setup, architecture and tests are described in [CONTRIBUTING.md](CONTRIBUTING.md).

## License 📄

[The MIT License](https://piecioshka.mit-license.org) @ 2026
