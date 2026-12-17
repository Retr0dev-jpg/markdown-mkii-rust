//! Commands about notes and their text.

use std::collections::{HashMap, HashSet};

use mkii_core::{
    Error, Result,
    markdown::{
        self, Lang, Outline, RenderOptions, Rendered, facts, link_title,
        theme::{Accent, Theme},
        title_key,
    },
    settings::Settings,
    store::{Hit, Links, NewNote, Note, OpenNote, Patch, Store, VaultStatus, Version},
    tools,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::{
    state::{State, background, with},
    vault::device_available,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Boot {
    notes: Vec<Note>,
    settings: Settings,
    defaults: Settings,
    /// The archive has just been created.
    first: bool,
    vault: VaultStatus,
    platform: &'static str,
    /// Windows Hello or the biometrics of Android can be used.
    device: bool,
    version: &'static str,
    folder: String,
}

#[tauri::command]
pub async fn boot(app: AppHandle) -> Result<Boot> {
    let device = {
        let app = app.clone();
        background(move || Ok(device_available(&app))).await.unwrap_or(false)
    };
    with(&app, move |store| {
        let settings = store.settings()?;
        Ok(Boot {
            notes: store.catalog()?,
            settings: Settings::read(settings.as_deref()),
            defaults: Settings::default(),
            first: settings.is_none(),
            vault: store.vault_status()?,
            platform: std::env::consts::OS,
            device,
            version: env!("CARGO_PKG_VERSION"),
            folder: store.path().parent().map(|p| p.display().to_string()).unwrap_or_default(),
        })
    })
    .await
}

#[tauri::command]
pub async fn settings_set(app: AppHandle, settings: Settings) -> Result<()> {
    app.state::<State>().apply(&settings);
    with(&app, move |store| store.set_settings(&serde_json::to_string(&settings)?)).await
}

#[tauri::command]
pub async fn note_open(app: AppHandle, id: String) -> Result<OpenNote> {
    with(&app, move |store| store.read(&id)).await
}

#[tauri::command]
pub async fn note_create(app: AppHandle, note: NewNote) -> Result<OpenNote> {
    with(&app, move |store| {
        let created = store.create(&note)?;
        store.read(&created.id)
    })
    .await
}

#[tauri::command]
pub async fn note_save(app: AppHandle, id: String, rev: i64, text: String) -> Result<Note> {
    with(&app, move |store| store.save(&id, rev, &text)).await
}

#[tauri::command]
pub async fn notes_patch(app: AppHandle, ids: Vec<String>, patch: Patch) -> Result<Vec<Note>> {
    with(&app, move |store| store.patch(&ids, &patch)).await
}

#[tauri::command]
pub async fn notes_delete(app: AppHandle, ids: Vec<String>) -> Result<()> {
    with(&app, move |store| store.delete(&ids)).await
}

#[tauri::command]
pub async fn note_duplicate(app: AppHandle, id: String, title: String) -> Result<Note> {
    with(&app, move |store| store.duplicate(&id, &title)).await
}

#[tauri::command]
pub async fn note_links(app: AppHandle, id: String) -> Result<Links> {
    with(&app, move |store| store.links(&id)).await
}

#[tauri::command]
pub async fn versions(app: AppHandle, id: String) -> Result<Vec<Version>> {
    with(&app, move |store| store.versions(&id)).await
}

#[tauri::command]
pub async fn version_text(app: AppHandle, id: String, version: i64) -> Result<String> {
    with(&app, move |store| store.version_text(&id, version)).await
}

#[tauri::command]
pub async fn version_restore(app: AppHandle, id: String, version: i64) -> Result<OpenNote> {
    with(&app, move |store| store.restore_version(&id, version)).await
}

#[tauri::command]
pub async fn search(app: AppHandle, query: String) -> Result<Vec<Hit>> {
    with(&app, move |store| store.search(&query, 500)).await
}

/// Renames a category, or removes it when `to` is empty. Returns every note, because many can change.
#[tauri::command]
pub async fn rename_category(app: AppHandle, from: String, to: String) -> Result<Vec<Note>> {
    with(&app, move |store| {
        store.rename_category(&from, &to)?;
        store.catalog()
    })
    .await
}

#[tauri::command]
pub async fn rename_tag(app: AppHandle, from: String, to: String) -> Result<Vec<Note>> {
    with(&app, move |store| {
        store.rename_tag(&from, &to)?;
        store.catalog()
    })
    .await
}

/// How the interface looks now, for what is drawn here.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Look {
    pub accent: Accent,
    pub dark: bool,
    pub lang: Lang,
    pub remote_images: bool,
}

/// What a text needs from the archive to be drawn, read before drawing so that saving never waits for it.
#[derive(Default)]
struct Around {
    notes: HashSet<String>,
    embeds: HashMap<String, String>,
    files: HashSet<String>,
}

impl Around {
    fn read(store: &Store, text: &str) -> Result<Self> {
        let mut around = Around::default();
        let mut texts = vec![text.to_owned()];
        let mut first = true;
        while let Some(text) = texts.pop() {
            let found = facts(&text);
            around.files.extend(found.files.into_iter().filter(|f| store.file_available(f)));
            for title in found.links {
                let key = title_key(link_title(&title));
                let Some(id) = store.find_title(&title)? else { continue };
                if first
                    && text.contains("![[")
                    && !around.embeds.contains_key(&key)
                    && around.embeds.len() < 20
                    && let Ok(note) = store.read(&id)
                {
                    texts.push(note.text.clone());
                    around.embeds.insert(key.clone(), note.text);
                }
                around.notes.insert(key);
            }
            first = false;
        }
        Ok(around)
    }
}

fn file_url(id: &str) -> String {
    if cfg!(any(windows, target_os = "android")) { format!("http://att.localhost/{id}") } else { format!("att://localhost/{id}") }
}

/// The parsers go down one level for each level of nesting, so they get a deep stack.
fn draw(texts: Vec<String>, around: Around, look: Look, interactive: bool) -> Result<Vec<Rendered>> {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(move || {
            let options = RenderOptions {
                theme: Theme { accent: look.accent, dark: look.dark },
                lang: look.lang,
                remote_images: look.remote_images,
                file: &|id| around.files.contains(id).then(|| file_url(id)),
                exists: &|key| around.notes.contains(key),
                embed: &|key| around.embeds.get(key).cloned(),
                interactive,
            };
            texts
                .iter()
                .map(|text| {
                    let (html, outline) = markdown::render(text, &options);
                    Rendered { html, outline }
                })
                .collect()
        })?
        .join()
        .map_err(|_| Error::Invalid("the preview could not be drawn".into()))
}

#[tauri::command]
pub async fn render(app: AppHandle, text: String, look: Look) -> Result<Rendered> {
    let (text, around) = with(&app, move |store| Ok((Around::read(store, &text)?, text)).map(|(a, t)| (t, a))).await?;
    background(move || Ok(draw(vec![text], around, look, true)?.remove(0))).await
}

#[tauri::command]
pub async fn slides(app: AppHandle, text: String, look: Look) -> Result<Vec<String>> {
    let (text, around) = with(&app, move |store| Ok((Around::read(store, &text)?, text)).map(|(a, t)| (t, a))).await?;
    background(move || Ok(draw(tools::slides(&text), around, look, false)?.into_iter().map(|r| r.html).collect())).await
}

#[tauri::command]
pub async fn outline(text: String) -> Result<Outline> {
    background(move || Ok(markdown::outline(&text))).await
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tool {
    Format,
    Number,
    Toc,
    Sort,
}

/// Rewrites a text. `line` and `column` say where the cursor is, from zero.
#[tauri::command]
pub async fn tool(name: Tool, text: String, line: usize, column: usize) -> Result<String> {
    background(move || match name {
        Tool::Format => Ok(tools::format(&text)),
        Tool::Number => Ok(tools::number_headings(&text)),
        Tool::Toc => Ok(tools::table_of_contents(&text, line)),
        Tool::Sort => {
            let row = text.split('\n').nth(line).unwrap_or_default();
            tools::sort_table(&text, line, tools::column_at(row, column))
        }
    })
    .await
}

#[tauri::command]
pub async fn csv_table(csv: String) -> Result<String> {
    background(move || tools::csv_to_table(&csv)).await
}
