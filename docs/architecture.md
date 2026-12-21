# Architecture

## The three parts

```mermaid
flowchart LR
  ui[Interface: Svelte, CodeMirror] -->|commands| app[App: Tauri]
  app -->|events| ui
  app --> core[Core: Rust library]
  core --> db[(notes.mkii)]
```

The interface runs in the system web view (WebView2 on Windows, Android System WebView on Android). It holds no data
of its own: it asks the app, which calls the core on a background thread. The archive has one connection behind a lock, so
commands run one at a time.

## The archive

One SQLite file, `notes.mkii`, with notes, versions, attachments, settings and the full-text index.

- `note` has the text, the details shown in the list and a revision. A save says which revision it started from; if the note
  changed meanwhile the save fails with `conflict` and the interface puts the text in a new note.
- `version` keeps the previous text at most every ten minutes of work, up to a fixed number for each note.
- `file` keeps the attachments. The text refers to them as `mkii:<id>`. An attachment that no note or version uses is deleted.
- `fts` is the index for the search, without accents and case. Protected notes are not in it: they are searched in memory
  while they are unlocked.

It is in `%LOCALAPPDATA%\io.github.retr0devjpg.mkii` on Windows and in the private folder of the app on Android.

## Writing and saving

`NoteEditor` wraps one CodeMirror editor for the whole app. Each key reaches `app.text` and then the `Saver`, which:

1. waits 400 ms without keys, then sends the text with the last known revision;
2. keeps the text if the save fails, and tries again after 2 to 30 seconds;
3. keeps the text if the notes are locked, until they are unlocked;
4. creates a new note with the text if the old one changed or no longer exists.

Leaving a note, hiding the window and closing it flush the queue. When text cannot be saved, closing asks first.

A new note left without a word is deleted: when it is left, or at the next start if the system ended the app on it.

A change of note is one step: until the new text has arrived, keys belong to the note on the screen. While a new note is
being created the editor takes no keys.

## Preview

`markdown::render` turns the text into clean HTML: comrak parses it, syntect colours the code, RaTeX draws the formulas
and Merman the diagrams, both as SVG, and ammonia removes everything that could run or load. Each block carries its
line, used to keep the two panes aligned. `patch.ts` replaces only the blocks that changed, so pictures do not blink.

Pictures are served by the private address `att:`, which answers only with images. Web pictures appear only if the user
allows them. Links open in the browser of the system, and the page itself cannot navigate anywhere.

## Screen sizes

`app.kind` follows the width: phone below 720, tablet below 1100, PC above. The same parts are arranged in
`App.svelte`. On Android `MainActivity.kt` tells the page how much space the system bars and the keyboard take, because not
every web view does.

The colours come from one hue and one intensity in CSS (`oklch`), so an accent colour also tints the background.

## Motion

What comes, goes or changes place uses the transitions of Svelte, all in `lib/motion.ts`. Each is decided when it starts,
from the size of the screen and from what the app showed before: on a phone a note slides over the list and menus rise as
sheets, on a wide window they only fade and drift a little. States that change in place, such as a switch, are CSS
transitions in `app.css`.

The `animations` setting, or a system that asks for less motion, makes every transition last nothing and puts `still` on
`.app`, which stops the CSS ones. Closing a menu or a dialog gives the focus back at once, not when it has finished leaving,
and nothing that saves or types waits for a movement. The sheet for printing never moves.

## Files

Dialogs open in Rust. On Windows a file is written beside its destination and then renamed; on Android the system gives an
address, written through the file plugin. A restore first copies the current archive to `before-restore.mkii`.

A folder to import is walked from its path on Windows. Android gives no path: `FolderPlugin.kt` opens the folders of the
system and lists the files of the chosen one, and Rust reads those the notes need, one at a time, through the file plugin.

## Printing

The note is drawn again in light colours in `#print`, a part of the page that only the print styles show. On Windows the
web view prints the page. On Android it has no print command: `MainActivity.kt` gives the page to the print service of the
system, and tells the page when the system no longer needs the sheet.

## New versions

`update` in the core picks a release out of the list that GitHub gives: the newest finished version on the stable channel,
and the trial ones too (`1.2.3-beta.4`) on the beta channel. Without a choice in the settings the channel is the one of the
installed version. The addresses of the files are built from the address of the releases and the names of the files, never
taken from the answer. The app asks at the start, if the settings allow it, and when the user asks. It is the only request
the app makes by itself, and it carries nothing but the version of the app.

On Windows the updater of Tauri downloads the installer, checks its signature with the public key in `tauri.conf.json`
and runs it; the installer starts the app again. The signature names the version it was made for, so an older installer
cannot pass for a new one. On Android the app downloads the package, compares it with the size and
the SHA-256 that GitHub gives, and hands it to the installer of the system, which takes it only if it is signed like the
installed app and asks the user first. The first time Android also asks to allow installations from the app, and Play
Protect may offer to scan a package it has not seen.

## Notes of the first program

`legacy` opens a copy of the old archive or of one of its backups, read only, and copies notes, versions, attachments, tags
and dates. Protected notes need the old password or code; they arrive protected with the new one.
