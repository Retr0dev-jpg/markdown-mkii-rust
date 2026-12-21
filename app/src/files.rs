//! Everything that enters or leaves through a file. The system dialogs are opened here, so the interface never
//! handles a path.

use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
};

use mkii_core::{
    Error, Result,
    legacy::{Legacy, OldArchive},
    markdown::theme::Theme,
    store::{MAX_FILE, Note, Store, new_id},
    transfer::{self, Export, HtmlOptions, ImportReport, Tree},
};
use serde::Serialize;
use tauri::{
    AppHandle, DragDropEvent, Emitter, Manager, Window, WindowEvent,
    ipc::{InvokeBody, Request},
};
use tauri_plugin_dialog::{DialogExt, FilePath};
use tauri_plugin_fs::{FsExt, OpenOptions};

use crate::{
    commands::Look,
    state::{State, background, lock, with},
    vault::forget_device,
};

/// The name of a chosen file. On Android the address does not contain it.
fn name_of(app: &AppHandle, file: &FilePath) -> String {
    match file {
        FilePath::Path(path) => path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        FilePath::Url(url) => app.path().file_name(url.as_str()).unwrap_or_else(|| "file".into()),
    }
}

fn read(app: &AppHandle, file: FilePath, limit: usize) -> Result<Vec<u8>> {
    let mut options = OpenOptions::new();
    options.read(true);
    let mut data = Vec::new();
    app.fs().open(file, options)?.take(limit as u64 + 1).read_to_end(&mut data)?;
    if data.len() > limit { Err(Error::TooLarge) } else { Ok(data) }
}

/// Copies a chosen file into the private folder: SQLite needs a real path, which Android does not give.
fn copy_in(app: &AppHandle, file: FilePath) -> Result<Temporary> {
    let target = Temporary::new(app);
    let mut options = OpenOptions::new();
    options.read(true);
    std::io::copy(&mut app.fs().open(file, options)?, &mut std::fs::File::create(&target.0)?)?;
    Ok(target)
}

/// A file deleted when it is no longer needed.
struct Temporary(PathBuf);

impl Temporary {
    fn new(app: &AppHandle) -> Self {
        Temporary(app.state::<State>().work.join(format!("import-{}.tmp", new_id())))
    }
}

impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Asks where to save and writes there. Returns `false` when the user cancels.
fn save(app: &AppHandle, name: &str, write: impl FnOnce(&mut dyn Write) -> Result<()>) -> Result<bool> {
    let mut dialog = app.dialog().file().set_file_name(name);
    if let Some((_, extension)) = name.rsplit_once('.').filter(|_| cfg!(desktop)) {
        dialog = dialog.add_filter(extension.to_uppercase(), &[extension]);
    }
    match dialog.blocking_save_file() {
        None => Ok(false),
        Some(FilePath::Path(path)) => write_beside(&path, write).map(|()| true),
        // On Android the system gives only an address.
        Some(target) => {
            let mut options = OpenOptions::new();
            options.write(true).create(true).truncate(true);
            write(&mut app.fs().open(target, options)?)?;
            Ok(true)
        }
    }
}

/// Writes a new file and then puts it in place, so a failure leaves the one that was there.
fn write_beside(path: &Path, write: impl FnOnce(&mut dyn Write) -> Result<()>) -> Result<()> {
    let part = Temporary(path.with_file_name(format!(".mkii-{}.tmp", new_id())));
    let mut file = std::fs::File::create(&part.0)?;
    write(&mut file)?;
    file.sync_all()?;
    drop(file);
    Ok(std::fs::rename(&part.0, path)?)
}

fn save_export(app: &AppHandle, export: &Export) -> Result<bool> {
    save(app, &export.name, |file| Ok(file.write_all(&export.data)?))
}

// Notes from files

const NOTES: &[&str] = &["md", "markdown", "mdown", "mkd", "txt", "zip"];

fn import(store: &mut Store, files: Vec<(String, Vec<u8>)>) -> Result<ImportReport> {
    let mut report = ImportReport::default();
    let (zips, texts): (Vec<_>, Vec<_>) = files.into_iter().partition(|(name, _)| name.to_lowercase().ends_with(".zip"));
    let mut trees = vec![Tree::files(texts)];
    for (name, data) in zips {
        match Tree::zip(data) {
            Ok(tree) => trees.push(tree),
            Err(_) => report.failed.push(name),
        }
    }
    for tree in trees {
        let found = transfer::import_tree(store, &tree)?;
        report.added += found.added;
        report.known += found.known;
        report.failed.extend(found.failed);
    }
    Ok(report)
}

#[tauri::command]
pub async fn import_files(app: AppHandle) -> Result<Option<ImportReport>> {
    let handle = app.clone();
    let files = background(move || {
        let mut dialog = handle.dialog().file();
        if cfg!(desktop) {
            dialog = dialog.add_filter("Markdown", NOTES);
        }
        let Some(files) = dialog.blocking_pick_files() else { return Ok(None) };
        files.into_iter().map(|f| Ok((name_of(&handle, &f), read(&handle, f, 4 * MAX_FILE)?))).collect::<Result<Vec<_>>>().map(Some)
    })
    .await?;
    let Some(files) = files else { return Ok(None) };
    with(&app, move |store| import(store, files)).await.map(Some)
}

#[tauri::command]
pub async fn import_folder(app: AppHandle) -> Result<Option<ImportReport>> {
    #[cfg(desktop)]
    {
        let handle = app.clone();
        let folder = background(move || Ok(handle.dialog().file().blocking_pick_folder())).await?;
        let Some(folder) = folder else { return Ok(None) };
        let folder = folder.into_path().map_err(|e| Error::Invalid(e.to_string()))?;
        with(&app, move |store| transfer::import_tree(store, &Tree::folder(&folder)?)).await.map(Some)
    }
    #[cfg(target_os = "android")]
    {
        let handle = app.clone();
        let Some(files) = background(move || android::pick_folder(&handle)).await? else { return Ok(None) };
        let handle = app.clone();
        with(&app, move |store| transfer::import_tree(store, &android::tree(&handle, files))).await.map(Some)
    }
    #[cfg(target_os = "ios")]
    {
        let _ = app;
        Err(Error::Unsupported)
    }
}

/// Android gives no path to a folder: `FolderPlugin.kt` shows the folders and lists the files of the chosen one.
#[cfg(target_os = "android")]
pub mod android {
    use std::collections::HashMap;

    use mkii_core::{Error, Result, store::MAX_FILE, transfer::Tree};
    use serde::Deserialize;
    use tauri::{
        AppHandle, Manager, Url, Wry,
        plugin::{Builder, PluginHandle, TauriPlugin},
    };
    use tauri_plugin_dialog::FilePath;

    struct Folders(PluginHandle<Wry>);

    #[derive(Deserialize)]
    struct Picked {
        files: Option<Vec<Found>>,
    }

    #[derive(Deserialize)]
    pub struct Found {
        /// Inside the folder, with `/` between the names.
        path: String,
        uri: Url,
    }

    pub fn plugin() -> TauriPlugin<Wry> {
        Builder::new("folders")
            .setup(|app, api| {
                app.manage(Folders(api.register_android_plugin("io.github.retr0devjpg.mkii", "FolderPlugin")?));
                Ok(())
            })
            .build()
    }

    /// Nothing when the user chooses no folder.
    pub fn pick_folder(app: &AppHandle) -> Result<Option<Vec<Found>>> {
        let picked: Picked = app.state::<Folders>().0.run_mobile_plugin("pick", ()).map_err(|e| Error::Invalid(e.to_string()))?;
        Ok(picked.files)
    }

    /// The files are read one at a time, and only those the notes need.
    pub fn tree(app: &AppHandle, files: Vec<Found>) -> Tree<'_> {
        let places: HashMap<String, Url> = files.into_iter().map(|f| (f.path, f.uri)).collect();
        let mut paths: Vec<String> = places.keys().cloned().collect();
        paths.sort();
        let read = move |path: &str| super::read(app, FilePath::Url(places.get(path).ok_or(Error::NotFound)?.clone()), MAX_FILE);
        Tree { paths, read: Box::new(read) }
    }
}

#[derive(Clone, Serialize)]
struct Dropped {
    /// Files that can become notes.
    notes: usize,
    others: usize,
}

fn is_note(path: &Path) -> bool {
    path.is_dir() || path.extension().is_some_and(|e| NOTES.contains(&e.to_string_lossy().to_lowercase().as_str()))
}

/// Files dragged onto the window wait here until the interface says what to do with them.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if let WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) = event {
        let notes = paths.iter().filter(|p| is_note(p)).count();
        let dropped = Dropped { notes, others: paths.len() - notes };
        *lock(&window.state::<State>().dropped) = paths.clone();
        let _ = window.emit("files-dropped", dropped);
    }
}

fn take_dropped(app: &AppHandle) -> Vec<PathBuf> {
    std::mem::take(&mut *lock(&app.state::<State>().dropped))
}

#[tauri::command]
pub async fn import_dropped(app: AppHandle) -> Result<ImportReport> {
    let paths = take_dropped(&app);
    with(&app, move |store| {
        let mut report = ImportReport::default();
        let mut files = Vec::new();
        for path in paths.into_iter().filter(|p| is_note(p)) {
            if path.is_dir() {
                let found = transfer::import_tree(store, &Tree::folder(&path)?)?;
                report.added += found.added;
                report.known += found.known;
                report.failed.extend(found.failed);
            } else {
                files.push((path.file_name().unwrap_or_default().to_string_lossy().into_owned(), std::fs::read(&path)?));
            }
        }
        let found = import(store, files)?;
        report.added += found.added;
        report.known += found.known;
        report.failed.extend(found.failed);
        Ok(report)
    })
    .await
}

// Attachments. Each command returns the Markdown to write in the note.

fn attach(store: &mut Store, note: &str, files: Vec<(String, Vec<u8>)>) -> Result<Vec<String>> {
    files.iter().map(|(name, data)| store.attach(note, name, data)).collect()
}

#[tauri::command]
pub async fn attach_files(app: AppHandle, id: String) -> Result<Vec<String>> {
    let handle = app.clone();
    let files = background(move || {
        let files = handle.dialog().file().blocking_pick_files().unwrap_or_default();
        files.into_iter().map(|f| Ok((name_of(&handle, &f), read(&handle, f, MAX_FILE)?))).collect::<Result<Vec<_>>>()
    })
    .await?;
    with(&app, move |store| attach(store, &id, files)).await
}

#[tauri::command]
pub async fn attach_dropped(app: AppHandle, id: String) -> Result<Vec<String>> {
    let paths = take_dropped(&app);
    with(&app, move |store| {
        let mut files = Vec::new();
        for path in paths.iter().filter(|p| p.is_file()) {
            if path.metadata()?.len() > MAX_FILE as u64 {
                return Err(Error::TooLarge);
            }
            files.push((path.file_name().unwrap_or_default().to_string_lossy().into_owned(), std::fs::read(path)?));
        }
        attach(store, &id, files)
    })
    .await
}

/// A picture pasted into the editor: the body is the file, the headers say the note and the name.
#[tauri::command]
pub async fn attach_bytes(app: AppHandle, request: Request<'_>) -> Result<String> {
    let header = |name: &str| {
        let value = request.headers().get(name).and_then(|v| v.to_str().ok()).unwrap_or_default();
        percent_encoding::percent_decode_str(value).decode_utf8_lossy().into_owned()
    };
    let (note, name) = (header("x-note"), header("x-name"));
    let data = match request.body() {
        InvokeBody::Raw(data) => data.clone(),
        // Android has no binary channel: the bytes arrive as a list of numbers.
        InvokeBody::Json(value) => serde_json::from_value(value.clone())?,
    };
    with(&app, move |store| store.attach(&note, &name, &data)).await
}

#[tauri::command]
pub async fn file_save(app: AppHandle, id: String) -> Result<bool> {
    let (info, data) = with(&app, move |store| store.file(&id)).await?;
    background(move || save_export(&app, &Export { name: info.name, data })).await
}

// Export

#[tauri::command]
pub async fn export_markdown(app: AppHandle, ids: Vec<String>) -> Result<bool> {
    let export = with(&app, move |store| transfer::export_markdown(store, &ids)).await?;
    background(move || save_export(&app, &export)).await
}

#[tauri::command]
pub async fn export_html(app: AppHandle, id: String, look: Look, toc: bool) -> Result<bool> {
    let options =
        HtmlOptions { theme: Theme { accent: look.accent, dark: look.dark }, lang: look.lang, toc, remote_images: look.remote_images };
    let export = with(&app, move |store| transfer::export_html(store, &id, &options)).await?;
    background(move || save_export(&app, &export)).await
}

// The whole archive

#[tauri::command]
pub async fn backup_create(app: AppHandle, name: String) -> Result<bool> {
    let copy = Temporary::new(&app);
    let path = copy.0.clone();
    with(&app, move |store| store.backup_to(&path)).await?;
    background(move || {
        save(&app, &name, |file| {
            std::io::copy(&mut std::fs::File::open(&copy.0)?, file)?;
            Ok(())
        })
    })
    .await
}

/// Returns `false` when the user cancels. The interface starts again after a restore.
#[tauri::command]
pub async fn backup_restore(app: AppHandle) -> Result<bool> {
    let handle = app.clone();
    let copy = background(move || {
        let mut dialog = handle.dialog().file();
        if cfg!(desktop) {
            dialog = dialog.add_filter("Markdown MkII", &["mkii"]);
        }
        dialog.blocking_pick_file().map(|f| copy_in(&handle, f)).transpose()
    })
    .await?;
    let Some(copy) = copy else { return Ok(false) };
    with(&app, move |store| store.restore_from(&copy.0)).await?;
    Ok(true)
}

#[tauri::command]
pub async fn reset_all(app: AppHandle) -> Result<()> {
    with(&app, |store| store.reset()).await?;
    background(move || forget_device(&app)).await
}

// The archive of the previous program

#[cfg(windows)]
fn old_archive(app: &AppHandle) -> Option<PathBuf> {
    // Trial data must not reach the real notes.
    if std::env::var_os("MKII_DATA_DIR").is_some() {
        return None;
    }
    let path = app.path().local_data_dir().ok()?.join("Markdown MkII").join("notes.db");
    path.is_file().then_some(path)
}

#[cfg(not(windows))]
fn old_archive(_: &AppHandle) -> Option<PathBuf> {
    None
}

/// Whether the previous program left its notes on this computer.
#[tauri::command]
pub async fn old_archive_find(app: AppHandle) -> Result<bool> {
    background(move || Ok(old_archive(&app).is_some())).await
}

/// Opens the old archive found on this computer, or one chosen by the user.
#[tauri::command]
pub async fn old_archive_pick(app: AppHandle, found: bool) -> Result<Option<OldArchive>> {
    background(move || {
        let state = app.state::<State>();
        let opened = if found {
            Legacy::open(&old_archive(&app).ok_or(Error::NotFound)?, &state.work)?
        } else {
            let mut dialog = app.dialog().file();
            if cfg!(desktop) {
                dialog = dialog.add_filter("Markdown MkII", &["db", "zip", "mkbak", "backup"]).add_filter("*", &["*"]);
            }
            match dialog.blocking_pick_file() {
                // A desktop path also gives the changes that SQLite keeps in a file next to it.
                Some(FilePath::Path(path)) => Legacy::open(&path, &state.work)?,
                Some(file) => Legacy::open(&copy_in(&app, file)?.0, &state.work)?,
                None => return Ok(None),
            }
        };
        let summary = opened.summary()?;
        *lock(&state.legacy) = Some(opened);
        Ok(Some(summary))
    })
    .await
}

#[derive(Serialize)]
pub struct Imported {
    report: ImportReport,
    notes: Vec<Note>,
}

/// `secret` is the old password, or nothing to leave the protected notes out.
#[tauri::command]
pub async fn old_archive_import(app: AppHandle, secret: Option<zeroize::Zeroizing<String>>) -> Result<Imported> {
    let handle = app.clone();
    with(&app, move |store| {
        let state = handle.state::<State>();
        let mut legacy = lock(&state.legacy);
        let report = legacy.as_ref().ok_or(Error::NotFound)?.import(store, secret.as_ref().map(|s| s.as_str()))?;
        *legacy = None;
        Ok(Imported { report, notes: store.catalog()? })
    })
    .await
}

#[tauri::command]
pub async fn old_archive_cancel(app: AppHandle) -> Result<()> {
    background(move || {
        *lock(&app.state::<State>().legacy) = None;
        Ok(())
    })
    .await
}
