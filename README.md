# Markdown MkII Rust Edition

Markdown notes for Windows and Android 8 or later. Notes are stored in a SQLite file on the device. There is no account
and no sync. The only thing the app asks the network by itself is whether GitHub has a new version, and that can be
turned off.

![A note with its preview beside it](docs/app.png)

This is a beta. Keep a backup of your notes.

It replaces the first Markdown MkII, written in C#, and shares no code with it. Notes from the old app can be imported,
including the protected ones.

## Download

The Windows installer and the Android test package are in the
[releases](https://github.com/Retr0dev-jpg/markdown-mkii-rust/releases). The installer is not signed, so SmartScreen shows
a warning.

## Features

- Editor with a preview beside it, `[[links]]` between notes, `#tags`, find and replace
- Tables, task lists, footnotes, callouts, code highlighting, LaTeX formulas, Mermaid diagrams
- Categories, favourites, archive, trash, and a board of a note's tasks
- Several notes changed in one go: category, tags, colour, protection, export
- Search in titles and text
- Password protection for single notes, with a hint, a recovery code and fingerprint or Windows Hello unlock
- Previous versions of each note
- Backup to a single file, import from Markdown or ZIP, export to Markdown or HTML
- The app says when there is a new version and installs it when asked, on a stable or a beta channel
- On Android, twenty icons to choose from

The interface is in Italian and English.

## Not there yet

- Sync between devices
- More than one note open at a time
- Printing and folder import on Android

The other limits are in [docs/limits.md](docs/limits.md).

## Build

Needs Rust 1.95, Node 22 and, on Windows, the Visual Studio C++ build tools.

```powershell
npm install
npm run tauri dev
npm run tauri build
```

Android setup and tests: [docs/development.md](docs/development.md). How the code is organised:
[docs/architecture.md](docs/architecture.md). How protected notes are encrypted:
[docs/protected-notes.md](docs/protected-notes.md).

Bugs, ideas and pull requests: [CONTRIBUTING.md](CONTRIBUTING.md). Security problems: [SECURITY.md](SECURITY.md).

## Licence

[GPL-3.0](LICENSE)
