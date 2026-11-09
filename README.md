<div align="center">

<img src="./src-tauri/icons/icon.png" alt="Git Events Monitor icon" width="160" height="160">

</div>

# Git Events Monitor 🛰️

<!-- prettier-ignore-start -->

[![github-ci](https://github.com/piecioshka/git-events-monitor/actions/workflows/ci.yml/badge.svg)](https://github.com/piecioshka/git-events-monitor/actions/workflows/ci.yml)
![version](https://img.shields.io/badge/version-0.1.0-orange.svg)
[![Platforms](https://img.shields.io/badge/platforms-macOS-lightgrey?logo=apple)](#install-)
[![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)](https://tauri.app/)
![rust](https://img.shields.io/badge/Rust-2021-b7410e.svg?logo=rust&logoColor=white)
![typescript](https://img.shields.io/badge/TypeScript-7-3178c6.svg?logo=typescript&logoColor=white)
![vitest](https://img.shields.io/badge/tested%20with-Vitest-6e9f18.svg?logo=vitest&logoColor=white)
![prettier](https://img.shields.io/badge/code%20style-Prettier-f7b93e.svg?logo=prettier&logoColor=black)
[![conventional commits](https://img.shields.io/badge/Conventional%20Commits-1.0.0-fe5196.svg?logo=conventionalcommits&logoColor=white)](https://www.conventionalcommits.org)
[![Menu bar](https://img.shields.io/badge/lives%20in-menu%20bar-blue)](#features-)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](https://piecioshka.mit-license.org)

<!-- prettier-ignore-end -->

> Know the moment your remotes move. It fetches on its own and pulls only when you ask.

![Git Events Monitor](screenshots/hero.png)

You clone dozens of repositories into one folder: a client project, its infrastructure, a few forks, docs. Teammates push all day, and you find out only when you open the right one. Git Events Monitor sits in the macOS menu bar, quietly runs `git fetch` across every repository it finds under your folders, and tells you what changed: new commits, force pushes, new branches, moved tags.

In the background it only fetches, so your working trees and local branches stay exactly as you left them. When a repository is behind, one click on Pull fast-forwards it, and it never merges, rebases or stashes.

## Features ✨

- 🔔 Native macOS notification when a remote moves _(new commits, force push, new or deleted branch, new, moved or deleted tag; one notification per repository; on GitHub a click opens the commit, tag or branch)_
- 📂 Finds every repository in the folders you pick, however deep _(skips `node_modules` and `tmp`, add as many workspaces as you like)_
- 🛡️ Background checks only fetch _(your files and local branches change only when you press Pull, and local tags never do)_
- ⬇️ One-click pull and push per repository _(pull is fast-forward only, push never forces; shown only when they can work)_
- 🔌 Tells you why a repository is unreachable _(VPN not connected vs. missing SSH key, shown in red without notification spam)_
- 🔑 Shows which SSH key git will use for every SSH host _(identity files, agent keys and an IdentitiesOnly warning, with the key shown next to each repository; read-only)_
- 🗂️ One glance per repository _(latest remote commit with author and date, your branch ahead/behind, unpushed commits, untracked files and a label on private GitHub repositories)_
- ⏱️ Checks every 5 minutes in the background _(1 to 120 minutes, or only when you press refresh)_
- 🪶 Lightweight _(about 12 MB, built with Tauri and Rust, no Electron)_
- 📜 One feed of every event from all your repositories _(grouped into collapsible days, color-coded, filterable by event type)_
- 🔗 Commits, tags, branches and repositories link to their pages on GitHub _(from the repository list, the event feed and the details)_
- 🌳 List or folder tree with collapse all, sorted your way _(newest commit, repo name, or most commits to pull)_
- 🔎 Instant filter, problems-only and unsynced-only views, keyboard shortcuts _(`⌘K` or `/` to search, `?` for the cheat sheet)_
- 🔊 A sound when something changes _(pick one from the list, set its volume, preview it in Settings, or turn it off)_
- 🙈 Ignore a repository you do not work on _(no checks, no list entry, no notifications; restore it in Settings)_
- 🚀 Starts at login, lives in the menu bar _(both optional)_
- 🎨 21 color themes _(Darcula, the whole Monokai Pro family with its two light variants, Nord, Dracula, One Dark, Gruvbox, Solarized, Tokyo Night, Catppuccin and five of its own)_
- ↔️ Three window widths and three heights _(the wide mode adds labels next to the toolbar icons)_
- 🧹 Clean uninstall from Settings _(removes the app and all its data, never your repositories or SSH keys)_

## Screenshots 📸

| Details of a repository | Settings |
| --- | --- |
| ![Repository details](screenshots/details-dark.png) | ![Settings](screenshots/settings-dark.png) |
| **Keyboard shortcuts** | **SSH keys** |
| ![Cheat sheet](screenshots/cheatsheet-dark.png) | ![SSH keys](screenshots/ssh-dark.png) |
| **Tree view** | **Events** |
| ![Tree view](screenshots/tree-dark.png) | ![Events](screenshots/events-dark.png) |

## How it works 🔍

1. You add one or more workspace folders.
2. Every few minutes the app walks them, finds Git repositories (except the ones you chose to ignore) and runs `git fetch --all --prune --no-tags` in each (repositories on the same host one after another over one shared SSH connection, never asking for passwords).
3. Remote tags are read with `git ls-remote`, so nothing is written to your local tags.
4. It compares the remote branches and tags with the previous check and turns the difference into events and notifications.
5. Nothing in your working tree changes until you press Pull on a repository that is behind.

## Install 📦

Requires macOS. Build from source with one command:

```sh
npm install
npm run install:app
```

This builds the app and copies it to `/Applications`. Details are in [CONTRIBUTING.md](CONTRIBUTING.md). To remove it with all its data, use Uninstall in Settings.

## Contributing 🤝

Development setup, architecture and tests are described in [CONTRIBUTING.md](CONTRIBUTING.md).

## License 📄

[The MIT License](https://piecioshka.mit-license.org) @ 2026
