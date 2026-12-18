# Limits

- No synchronisation between devices. A backup file moves everything from one to another.
- A new version is never installed by itself: the app says that there is one and installs it when asked. On Windows that
  needs a release signed with the [key of the updater](development.md#the-key-of-the-updater); otherwise the app opens the
  page of the release. On Android the published package is for arm64 only.
- One window, one open note.
- On Android a folder cannot be imported: choose its files, or a ZIP of the folder. There is no print command; export the
  HTML page and print it from the browser.
- On Android the app does not appear in the "Open with" list for Markdown files: import them from the app.
- Formulas follow KaTeX. What RaTeX cannot read is shown as written, with the error.
- Diagrams use the Mermaid syntax that Merman supports. The others show the source and the error.
- An attachment can be up to 100 MB; only images are drawn inside the note.
- See also the [limits of protected notes](protected-notes.md#limits).
