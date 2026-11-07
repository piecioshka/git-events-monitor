# Git Events Monitor

A macOS menu bar app that watches your local Git repositories and tells you when something new lands on their remotes: new commits, force pushes, new or deleted branches and tags.

<!-- prettier-ignore-start -->
![Repository list, light theme](screenshots/list-light.png)
![Repository list, dark theme](screenshots/list-dark.png)
<!-- prettier-ignore-end -->

## Features

- 📡 Finds Git repositories inside the folders you pick and keeps them up to date in the background
- 🔔 Native notification when a remote gets new commits, a force push, or a new or deleted branch or tag
- 🗂️ One list with the latest remote commit, how far your branch is ahead or behind, and a short history of events per repository
- 🔎 Instant filter by name or path
- 🛡️ Never touches your working trees: your files and checked-out branch stay as they are
- 🔌 Tells apart a missing VPN connection from an SSH key problem, so you know what to fix
- 🌙 Light and dark theme, English and Polish
- ⌨️ Keyboard shortcuts for everything, with a cheat sheet under `?`
- 🚀 Lives in the menu bar and can start at login

## Install

Download the latest `.dmg` from the Releases page, open it and drag the app to Applications.

## Contributing

Build instructions and architecture notes are in [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](https://piecioshka.mit-license.org)
