<div align="center">

<img src="./src-tauri/icons/icon.png" alt="Git Events Monitor icon" width="160" height="160">

# Git Events Monitor 🛰️

**Know the moment your remotes move.**

A macOS menu bar app that fetches every repository in your folders on its own and pulls only when you ask.

<!-- prettier-ignore-start -->
[![github-ci](https://github.com/piecioshka/git-events-monitor/actions/workflows/ci.yml/badge.svg)](https://github.com/piecioshka/git-events-monitor/actions/workflows/ci.yml)
![version](https://img.shields.io/badge/version-0.1.0-orange.svg)
[![Platforms](https://img.shields.io/badge/platforms-macOS-lightgrey?logo=apple)](#requirements-)
[![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)](https://tauri.app/)
[![Menu bar](https://img.shields.io/badge/lives%20in-menu%20bar-blue)](#features-)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](https://piecioshka.mit-license.org)
<!-- prettier-ignore-end -->

</div>

![Git Events Monitor](docs/banner.png)

## Why Git Events Monitor? 💡

You clone dozens of repositories into one folder: a client project, its infrastructure, a few forks, docs. Teammates push all day, and you find out only when you open the right one. Git Events Monitor sits in the macOS menu bar, quietly runs `git fetch` across every repository it finds under your folders, and tells you what changed: new commits, force pushes, new branches, moved tags.

In the background it only fetches, so your working trees and local branches stay exactly as you left them. When a repository is behind, one click on Pull fast-forwards it, and it never merges, rebases or stashes.

## How it works 🔍

1. You add one or more workspace folders.
2. Every few minutes the app walks them, finds Git repositories (except the ones you chose to ignore) and runs `git fetch --all --prune --no-tags` in each (repositories on the same host one after another over one shared SSH connection, never asking for passwords).
3. Remote tags are read with `git ls-remote`, so nothing is written to your local tags.
4. It compares the remote branches and tags with the previous check and turns the difference into events and notifications.
5. Nothing in your working tree changes until you press Pull on a repository that is behind.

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
- 🗄️ Settings list every place the app keeps files on disk _(each with Show in Finder)_
- 🧹 Clean uninstall from Settings _(moves the app and all its data to the Trash in one dated folder, never your repositories or SSH keys)_
- 🏷️ Version and build always visible _(top bar and About)_

## Screenshots 📸

| Details of a repository | Settings |
| --- | --- |
| ![Repository details](docs/screenshots/details-dark.png) | ![Settings](docs/screenshots/settings-dark.png) |
| **Keyboard shortcuts** | **SSH keys** |
| ![Cheat sheet](docs/screenshots/cheatsheet-dark.png) | ![SSH keys](docs/screenshots/ssh-dark.png) |
| **Tree view** | **Events** |
| ![Tree view](docs/screenshots/tree-dark.png) | ![Events](docs/screenshots/events-dark.png) |

## Requirements 💻

- macOS on Apple Silicon for the prebuilt release; other Macs can build from source

## Installation 📦

Download the latest release from [GitHub Releases](https://github.com/piecioshka/git-events-monitor/releases/latest):

- `Git.Events.Monitor_<version>_aarch64.dmg` - disk image for Macs with Apple Silicon; open it and drag the app to Applications.

You can also build the app yourself and copy it to Applications with one command:

```sh
npm install
npm run install:app
```

Details are in [CONTRIBUTING.md](CONTRIBUTING.md). To remove the app with all its data, use Uninstall in Settings.

### Opening on macOS

A copy built on your own Mac opens right away. The app is not notarized by Apple, so a copy that came from another computer is blocked by macOS on the first launch:

1. Open **Git Events Monitor** from Applications, then close the warning.
2. Open **System Settings** > **Privacy & Security**, scroll down and click **Open Anyway** next to Git Events Monitor.
3. Confirm with **Open**.

Or, from the Terminal:

```bash
xattr -dr com.apple.quarantine "/Applications/Git Events Monitor.app"
```

macOS remembers the choice, so later launches start normally.

## Contributing 🛠️

Building from source, tests and architecture are described in [CONTRIBUTING.md](CONTRIBUTING.md).

## License 📄

[The MIT License](https://piecioshka.mit-license.org) @ 2026
