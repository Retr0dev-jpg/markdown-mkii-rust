# AGENTS.md

Short guide for AI agents and new contributors. Documentation, code and comments are in English.

## Map

| Path | Contents |
| --- | --- |
| `crates/core` | Everything that does not need a window: archive (`store`), keys (`crypto`), Markdown to HTML (`markdown`), text commands (`tools`), import and export (`transfer`), the archive of the first program (`legacy`), settings. |
| `app` | Tauri: window, commands called by the interface, system dialogs, biometrics. `gen/android` is the Android project and is kept in git. |
| `ui` | Svelte interface, made of the pieces of the library [mkii-ui](https://github.com/Retr0dev-jpg/mkii-ui). `src/lib` has the state and the logic, `src/parts` the pieces of the screen, `src/lib/gen` the types generated from Rust, `src/styles/app.css` only what belongs to a note. |
| `tests` | Checks that drive the real app, on Windows and on Android. |
| `docs` | Architecture, protected notes, development, limits. |

## Commands

```powershell
cargo test -p mkii-core
cargo clippy --workspace --all-targets
npm run check
npm test
npm run test:app
npm run test:android
```

`npm run test:app` needs a built app: `npm run tauri build -- --debug --no-bundle`. `npm run test:android` needs a device
with a debug package and deletes its data: see [docs/development.md](docs/development.md#tests).

## Rules

- **No warnings** from clippy and svelte-check. `cargo fmt` before finishing.
- **Existing crates first.** Markdown, formulas, diagrams, ciphers and the editor come from well-known packages.
- **The archive** changes only through `Store`, inside a transaction. A new schema needs a higher `SCHEMA`, a migration in `migrate` and a test.
- **Protected text** is never written to disk or to a log in the clear: not in the search index, not in temporary files.
- **Keys and passwords** live in `Zeroizing`.
- **The interface never sees a path.** Dialogs open in `app/src/files.rs`; dropped files wait in `State`.
- **Permissions** in `app/capabilities` stay minimal: a new need becomes a command of ours, not a general permission.
- **HTML** shown in the page comes only from `markdown::html`, which cleans it. Nothing else may use `{@html}`: it is written once, in `parts/Drawn.svelte`.
- **The look** comes from mkii-ui. A button, a field, a menu, a colour or a size that is not about notes is changed there, and no global class is written here for something the library has. The tests find its pieces by role and name, never by its class names.
- **Text changes** go through `NoteEditor`, so undo works, and reach the archive through `Saver`, so nothing typed is lost.
- **Texts of the interface** are in `ui/src/lib/i18n.svelte.ts`, in both languages, the few words of the library's pieces included (`setTexts` in `App.svelte`).
- **Types** shared with the interface derive `TS` in Rust; `cargo test -p mkii-core` writes them again.
- **Trial data:** set `MKII_DATA_DIR`. Never test on the real archive.
- **Version:** only in `Cargo.toml`, with a section in `CHANGELOG.md`. A new one on `main` publishes a release.
- **Comments** are brief and say only what the code does not.
