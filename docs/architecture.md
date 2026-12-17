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

## Files

Dialogs open in Rust. On Windows a file is written beside its destination and then renamed; on Android the system gives an
address, written through the file plugin. A restore first copies the current archive to `before-restore.mkii`.

## Notes of the first program

`legacy` opens a copy of the old archive or of one of its backups, read only, and copies notes, versions, attachments, tags
and dates. Protected notes need the old password or code; they arrive protected with the new one.
