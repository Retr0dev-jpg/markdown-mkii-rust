//! The archive: one SQLite file with notes, versions, attachments and preferences.

mod files;
mod labels;
mod search;
mod vault;

#[cfg(test)]
mod tests;

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use rusqlite::{Connection, OpenFlags, OptionalExtension, backup::Backup, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    Error, Result, crypto,
    markdown::{FILE_SCHEME, Facts, clean_tag, facts, title_key},
};

pub use files::{FileInfo, MAX_FILE, clean_name};
pub use search::Hit;
pub use vault::VaultStatus;
use vault::{Details, Unlocked};

const SCHEMA: i64 = 1;
/// "MKII", so a file can be recognised before it is read.
const APPLICATION_ID: i64 = 0x4D4B_4949;

/// A version is kept when the previous one is at least this old.
const VERSION_EVERY: i64 = 10 * 60 * 1000;
const VERSIONS_KEPT: i64 = 50;
pub const MAX_TEXT: usize = 20 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum State {
    Live,
    Archived,
    Trash,
}

impl State {
    fn from_db(value: i64) -> Self {
        match value {
            1 => State::Archived,
            2 => State::Trash,
            _ => State::Live,
        }
    }
}

/// Everything the lists need to know about a note.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Note {
    pub id: String,
    /// Empty when the note has no text, or when it is hidden and locked.
    pub title: String,
    pub excerpt: String,
    pub kind: String,
    pub category: String,
    pub color: String,
    pub favorite: bool,
    pub state: State,
    pub protected: bool,
    /// Protected with its title hidden as well.
    pub hidden: bool,
    pub tags: Vec<String>,
    /// Tags written in the text, as a part of `tags`.
    pub inline_tags: Vec<String>,
    #[ts(type = "number")]
    pub created: i64,
    #[ts(type = "number")]
    pub updated: i64,
    #[ts(type = "number")]
    pub rev: i64,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct OpenNote {
    pub note: Note,
    pub text: String,
}

#[derive(Debug, Clone, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export, optional_fields)]
pub struct Patch {
    pub favorite: Option<bool>,
    pub color: Option<String>,
    pub category: Option<String>,
    pub add_tags: Option<Vec<String>>,
    pub remove_tags: Option<Vec<String>>,
    pub state: Option<State>,
}

#[derive(Debug, Clone, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export, optional_fields)]
pub struct NewNote {
    pub text: String,
    pub category: Option<String>,
    pub tags: Option<Vec<String>>,
    pub color: Option<String>,
    pub protected: Option<bool>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct Version {
    #[ts(type = "number")]
    pub id: i64,
    #[ts(type = "number")]
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct NoteRef {
    pub title: String,
    /// Missing when no note has this title.
    pub id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, TS)]
#[ts(export)]
pub struct Links {
    pub out: Vec<NoteRef>,
    pub back: Vec<NoteRef>,
}

/// A note with its history and attachments, coming from outside the archive.
#[derive(Debug, Clone)]
pub struct Import {
    pub text: String,
    pub category: String,
    pub tags: Vec<String>,
    pub color: String,
    pub favorite: bool,
    pub state: State,
    pub protected: bool,
    pub created: i64,
    pub updated: i64,
    /// Time and text of the previous versions.
    pub versions: Vec<(i64, String)>,
    pub files: Vec<ImportFile>,
}

impl Default for Import {
    fn default() -> Self {
        let at = now();
        Import {
            text: String::new(),
            category: String::new(),
            tags: Vec::new(),
            color: String::new(),
            favorite: false,
            state: State::Live,
            protected: false,
            created: at,
            updated: at,
            versions: Vec::new(),
            files: Vec::new(),
        }
    }
}

/// The texts refer to it as `attachment:<key>`.
#[derive(Debug, Clone)]
pub struct ImportFile {
    pub key: String,
    pub name: String,
    pub data: Vec<u8>,
}

pub struct Store {
    db: Connection,
    path: PathBuf,
    vault: Option<Unlocked>,
}

struct Row {
    rowid: i64,
    note: Note,
    body: Option<String>,
    sealed: Option<Vec<u8>>,
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Time-ordered random identifiers (UUID version 7), unique across devices.
pub fn new_id() -> String {
    let mut bytes = crypto::random::<16>();
    bytes[..6].copy_from_slice(&now().to_be_bytes()[2..]);
    bytes[6] = bytes[6] & 0x0F | 0x70;
    bytes[8] = bytes[8] & 0x3F | 0x80;
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let db = Connection::open(path)?;
        configure(&db)?;
        migrate(&db)?;
        let mut store = Store { db, path: path.to_owned(), vault: None };
        store.drop_unused_files()?;
        store.drop_blank_notes()?;
        Ok(store)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn settings(&self) -> Result<Option<String>> {
        meta_get(&self.db, "settings")
    }

    pub fn set_settings(&self, json: &str) -> Result<()> {
        serde_json::from_str::<serde_json::Value>(json)?;
        meta_set(&self.db, "settings", json)
    }

    /// Every note, most recent first. The interface filters and counts on its own copy.
    pub fn catalog(&self) -> Result<Vec<Note>> {
        let mut tags: HashMap<i64, Vec<(String, bool)>> = HashMap::new();
        let mut q = self.db.prepare("SELECT note, name, inline FROM tag ORDER BY name")?;
        let mut rows = q.query([])?;
        while let Some(r) = rows.next()? {
            tags.entry(r.get(0)?).or_default().push((r.get(1)?, r.get(2)?));
        }
        let mut q = self.db.prepare(&format!("SELECT {COLUMNS} FROM note ORDER BY updated DESC, id DESC"))?;
        let mut rows = q.query([])?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            let (rowid, mut note) = note_from(r)?;
            for (name, inline) in tags.remove(&rowid).unwrap_or_default() {
                if inline {
                    note.inline_tags.push(name.clone());
                }
                note.tags.push(name);
            }
            reveal(&mut note, rowid, self.vault.as_ref());
            out.push(note);
        }
        Ok(out)
    }

    pub fn note(&self, id: &str) -> Result<Note> {
        Ok(load(&self.db, self.vault.as_ref(), id)?.note)
    }

    pub fn read(&self, id: &str) -> Result<OpenNote> {
        let row = load(&self.db, self.vault.as_ref(), id)?;
        let text = text_of(&row, self.vault.as_ref())?;
        Ok(OpenNote { note: row.note, text })
    }

    pub fn create(&mut self, new: &NewNote) -> Result<Note> {
        let import = Import {
            text: new.text.clone(),
            category: new.category.clone().unwrap_or_default(),
            tags: new.tags.clone().unwrap_or_default(),
            color: new.color.clone().unwrap_or_default(),
            protected: new.protected == Some(true),
            ..Default::default()
        };
        let vault = self.vault.as_ref();
        let tx = self.db.transaction()?;
        let (id, details) = insert(&tx, vault, &import)?;
        tx.commit()?;
        self.learn(details);
        self.note(&id)
    }

    /// Adds notes in groups, so a long import neither holds everything in memory nor starts again from nothing.
    /// Returns how many were added and how many were already there with the same text.
    pub fn import(&mut self, notes: impl IntoIterator<Item = Import>) -> Result<(usize, usize)> {
        let (mut added, mut known) = (0, 0);
        let mut notes = notes.into_iter().peekable();
        while notes.peek().is_some() {
            let mut learned = Vec::new();
            let tx = self.db.transaction()?;
            for note in notes.by_ref().take(50) {
                let title = title_key(&facts(&note.text).title);
                let same = "SELECT count(*) FROM note WHERE title_key = ?1 AND body = ?2 AND state < 2";
                if note.files.is_empty() && tx.query_row(same, [&title, &note.text], |r| r.get::<_, i64>(0))? > 0 {
                    known += 1;
                    continue;
                }
                learned.extend(insert(&tx, self.vault.as_ref(), &note)?.1);
                added += 1;
            }
            tx.commit()?;
            self.learn(learned);
        }
        Ok((added, known))
    }

    /// Saves the text typed over revision `rev`. Anything that changed the note meanwhile is a conflict.
    pub fn save(&mut self, id: &str, rev: i64, text: &str) -> Result<Note> {
        check_size(text)?;
        let vault = self.vault.as_ref();
        let tx = self.db.transaction()?;
        let row = load(&tx, vault, id)?;
        if row.note.rev != rev {
            return Err(Error::Conflict);
        }
        let old = text_of(&row, vault)?;
        if old == text {
            return Ok(row.note);
        }
        let last: Option<i64> = tx.query_row("SELECT max(at) FROM version WHERE note = ?1", [row.rowid], |r| r.get(0))?;
        if last.is_none_or(|at| row.note.updated - at >= VERSION_EVERY) {
            keep_version(&tx, vault, &row, &old)?;
        }
        let details = write_text(&tx, vault, &row, text, now())?;
        tx.commit()?;
        self.learn(details);
        self.note(id)
    }

    /// Changes the details of several notes together, all or none.
    pub fn patch(&mut self, ids: &[String], patch: &Patch) -> Result<Vec<Note>> {
        let vault = self.vault.as_ref();
        let tx = self.db.transaction()?;
        let mut details = Vec::new();
        for id in ids {
            let row = load(&tx, vault, id)?;
            if let Some(favorite) = patch.favorite {
                tx.execute("UPDATE note SET favorite = ?2 WHERE id = ?1", params![row.rowid, favorite])?;
            }
            if let Some(color) = &patch.color {
                tx.execute("UPDATE note SET color = ?2 WHERE id = ?1", params![row.rowid, color])?;
            }
            if let Some(state) = patch.state {
                tx.execute("UPDATE note SET state = ?2 WHERE id = ?1", params![row.rowid, state as i64])?;
            }
            if patch.category.is_none() && patch.add_tags.is_none() && patch.remove_tags.is_none() {
                continue;
            }
            let category = match &patch.category {
                Some(name) => labels::category(&tx, name)?,
                None => row.note.category.clone(),
            };
            let added: Vec<String> = patch.add_tags.iter().flatten().map(|t| clean_tag(t)).filter(|t| !t.is_empty()).collect();
            let removed: Vec<String> = patch.remove_tags.iter().flatten().map(|t| clean_tag(t)).collect();
            if row.note.hidden {
                let vault = vault.ok_or(Error::Locked)?;
                let mut d = vault.hidden.get(&row.rowid).cloned().ok_or(Error::Damaged)?;
                d.category = category;
                d.tags.retain(|t| !removed.contains(t));
                d.tags.extend(added);
                d.tags.sort();
                d.tags.dedup();
                vault::seal_details(&tx, vault, row.rowid, id, &d)?;
                details.push((row.rowid, d));
                continue;
            }
            tx.execute("UPDATE note SET category = ?2 WHERE id = ?1", params![row.rowid, category])?;
            for tag in &removed {
                tx.execute("DELETE FROM tag WHERE note = ?1 AND name = ?2 AND inline = 0", params![row.rowid, tag])?;
            }
            for tag in &added {
                add_tag(&tx, row.rowid, tag)?;
            }
            let row = load(&tx, vault, id)?;
            index(&tx, &row)?;
        }
        tx.commit()?;
        self.learn(details);
        ids.iter().map(|id| self.note(id)).collect()
    }

    /// Keeps the unlocked details in step with what was just committed.
    fn learn(&mut self, details: impl IntoIterator<Item = (i64, Details)>) {
        if let Some(vault) = &mut self.vault {
            vault.hidden.extend(details);
        }
    }

    /// Deletes notes that are already in the trash, with their versions and attachments.
    pub fn delete(&mut self, ids: &[String]) -> Result<()> {
        let tx = self.db.transaction()?;
        for id in ids {
            let row = load(&tx, None, id)?;
            if row.note.state != State::Trash {
                return Err(Error::Invalid("only notes in the trash can be deleted".into()));
            }
            tx.execute("DELETE FROM fts WHERE rowid = ?1", [row.rowid])?;
            tx.execute("DELETE FROM note WHERE id = ?1", [row.rowid])?;
            if let Some(vault) = &mut self.vault {
                vault.hidden.remove(&row.rowid);
            }
        }
        tx.execute_batch("DELETE FROM file WHERE uid NOT IN (SELECT file FROM file_ref)")?;
        tx.commit()?;
        scrub(&self.db)
    }

    pub fn duplicate(&mut self, id: &str, title: &str) -> Result<Note> {
        let OpenNote { note, text } = self.read(id)?;
        let heading = format!("# {}", note.title);
        let text = match text.split_once('\n') {
            Some((first, rest)) if first.trim_end() == heading => format!("# {title}\n{rest}"),
            None if text.trim_end() == heading => format!("# {title}"),
            _ => text,
        };
        let own = note.tags.iter().filter(|t| !note.inline_tags.contains(t)).cloned().collect();
        self.create(&NewNote {
            text,
            category: Some(note.category),
            tags: Some(own),
            color: Some(note.color),
            protected: Some(note.protected),
        })
    }

    // Versions

    pub fn versions(&self, id: &str) -> Result<Vec<Version>> {
        let mut q = self
            .db
            .prepare("SELECT v.id, v.at FROM version v JOIN note n ON n.id = v.note WHERE n.uid = ?1 ORDER BY v.at DESC, v.id DESC")?;
        let rows = q.query_map([id], |r| Ok(Version { id: r.get(0)?, at: r.get(1)? }))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn version_text(&self, id: &str, version: i64) -> Result<String> {
        let row = load(&self.db, self.vault.as_ref(), id)?;
        version_text(&self.db, self.vault.as_ref(), row.rowid, version)
    }

    /// Brings an old text back. The current one becomes a version, so nothing is lost.
    pub fn restore_version(&mut self, id: &str, version: i64) -> Result<OpenNote> {
        let vault = self.vault.as_ref();
        let tx = self.db.transaction()?;
        let row = load(&tx, vault, id)?;
        let current = text_of(&row, vault)?;
        let text = version_text(&tx, vault, row.rowid, version)?;
        let mut details = None;
        if current != text {
            keep_version(&tx, vault, &row, &current)?;
            details = write_text(&tx, vault, &row, &text, now())?;
        }
        tx.commit()?;
        self.learn(details);
        self.read(id)
    }

    // Links

    pub fn links(&self, id: &str) -> Result<Links> {
        let row = load(&self.db, self.vault.as_ref(), id)?;
        let text = text_of(&row, self.vault.as_ref())?;
        let mut links = Links::default();
        for title in facts(&text).links {
            links.out.push(NoteRef { id: self.find_title(&title)?, title });
        }
        if row.note.title.is_empty() {
            return Ok(links);
        }
        let key = title_key(&row.note.title);
        let mut q = self
            .db
            .prepare("SELECT n.uid, n.title FROM link l JOIN note n ON n.id = l.note WHERE l.target = ?1 AND n.state < 2 AND n.id <> ?2 ORDER BY n.updated DESC")?;
        for found in q.query_map(params![key, row.rowid], |r| Ok(NoteRef { id: Some(r.get(0)?), title: r.get(1)? }))? {
            links.back.push(found?);
        }
        // The links of a protected note are not in the index: they would reveal what it talks about.
        for other in self.protected_rows()? {
            let Ok(text) = text_of(&other, self.vault.as_ref()) else { continue };
            if other.rowid != row.rowid && facts(&text).links.iter().any(|t| title_key(t) == key) {
                links.back.push(NoteRef { id: Some(other.note.id), title: other.note.title });
            }
        }
        Ok(links)
    }

    /// The note with this title, preferring active and recent ones.
    pub fn find_title(&self, title: &str) -> Result<Option<String>> {
        let key = title_key(title);
        if key.is_empty() {
            return Ok(None);
        }
        let found = self
            .db
            .query_row("SELECT uid FROM note WHERE title_key = ?1 AND state < 2 ORDER BY state, updated DESC LIMIT 1", [&key], |r| r.get(0))
            .optional()?;
        if found.is_some() {
            return Ok(found);
        }
        let Some(hidden) = self.vault.as_ref().and_then(|v| v.hidden.iter().find(|(_, d)| title_key(&d.title) == key)) else {
            return Ok(None);
        };
        Ok(self.db.query_row("SELECT uid FROM note WHERE id = ?1 AND state < 2", [hidden.0], |r| r.get(0)).optional()?)
    }

    /// Protected notes that are not in the trash, or none while they are locked.
    fn protected_rows(&self) -> Result<Vec<Row>> {
        let Some(vault) = &self.vault else { return Ok(Vec::new()) };
        let mut q = self.db.prepare("SELECT uid FROM note WHERE protected = 1 AND state < 2 ORDER BY updated DESC")?;
        let ids = q.query_map([], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?;
        ids.iter().map(|id| load(&self.db, Some(vault), id)).collect()
    }

    // Whole archive

    /// Writes a compact copy of the archive, without the key that only this device can use.
    pub fn backup_to(&self, target: &Path) -> Result<()> {
        if target.exists() {
            std::fs::remove_file(target)?;
        }
        self.db.execute("VACUUM INTO ?1", [target.to_str().ok_or_else(|| Error::Invalid("path".into()))?])?;
        let copy = Connection::open(target)?;
        copy.execute_batch("PRAGMA secure_delete = ON")?;
        vault::forget_device(&copy)?;
        copy.close().map_err(|(_, e)| e)?;
        Ok(())
    }

    /// Replaces everything with a backup, after keeping a copy of the current archive next to it.
    pub fn restore_from(&mut self, source: &Path) -> Result<PathBuf> {
        let from = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let recognised = from.pragma_query_value(None, "application_id", |r| r.get::<_, i64>(0)).is_ok_and(|id| id == APPLICATION_ID);
        let version: i64 = if recognised { from.pragma_query_value(None, "user_version", |r| r.get(0))? } else { 0 };
        if !(1..=SCHEMA).contains(&version) {
            return Err(Error::Unsupported);
        }
        let health: String = from.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
        if health != "ok" {
            return Err(Error::Damaged);
        }
        let safety = self.path.with_file_name("before-restore.mkii");
        self.backup_to(&safety)?;
        self.lock();
        Backup::new(&from, &mut self.db)?.run_to_completion(1000, Duration::ZERO, None)?;
        configure(&self.db)?;
        migrate(&self.db)?;
        vault::forget_device(&self.db)?;
        Ok(safety)
    }

    /// Deletes every note, attachment, version, password and preference.
    pub fn reset(&mut self) -> Result<()> {
        self.lock();
        let tx = self.db.transaction()?;
        tx.execute_batch("DELETE FROM fts; DELETE FROM note; DELETE FROM file; DELETE FROM meta;")?;
        tx.commit()?;
        let safety = self.path.with_file_name("before-restore.mkii");
        if safety.exists() {
            std::fs::remove_file(safety)?;
        }
        scrub(&self.db)
    }

    /// Deletes the new notes left without a word, such as when the system ends the app on one of them.
    fn drop_blank_notes(&mut self) -> Result<()> {
        let tx = self.db.transaction()?;
        tx.execute_batch(
            "CREATE TEMP TABLE blank AS SELECT id FROM note
                 WHERE protected = 0 AND state = 0 AND favorite = 0 AND category = '' AND color = ''
                   AND trim(body, '# ' || char(9, 10, 13)) = ''
                   AND id NOT IN (SELECT note FROM version) AND id NOT IN (SELECT note FROM tag) AND id NOT IN (SELECT note FROM file_ref);
             DELETE FROM fts WHERE rowid IN (SELECT id FROM blank);
             DELETE FROM note WHERE id IN (SELECT id FROM blank);
             DROP TABLE blank;",
        )?;
        Ok(tx.commit()?)
    }

    /// Deletes the attachments that no note uses any more.
    fn drop_unused_files(&mut self) -> Result<()> {
        self.db.execute("DELETE FROM file WHERE added < ?1 AND uid NOT IN (SELECT file FROM file_ref)", [now() - 24 * 60 * 60 * 1000])?;
        Ok(())
    }
}

fn configure(db: &Connection) -> Result<()> {
    db.busy_timeout(Duration::from_secs(5))?;
    db.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
    db.execute_batch("PRAGMA synchronous = FULL; PRAGMA foreign_keys = ON; PRAGMA secure_delete = ON; PRAGMA trusted_schema = OFF;")?;
    // A change that is not committed yet stays in memory, so text about to be encrypted never reaches the disk.
    db.execute_batch("PRAGMA cache_spill = OFF")?;
    Ok(())
}

fn migrate(db: &Connection) -> Result<()> {
    let version: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if version > SCHEMA {
        return Err(Error::Unsupported);
    }
    if version == 0 {
        let used: i64 = db.query_row("SELECT count(*) FROM sqlite_schema", [], |r| r.get(0))?;
        if used > 0 {
            return Err(Error::Unsupported);
        }
        db.execute_batch(&format!(
            "BEGIN; {}; PRAGMA application_id = {APPLICATION_ID}; PRAGMA user_version = {SCHEMA}; COMMIT;",
            include_str!("schema.sql")
        ))?;
    }
    Ok(())
}

/// Rebuilds the file so that deleted or encrypted text does not survive in free pages, in the index, or in the log.
fn scrub(db: &Connection) -> Result<()> {
    db.execute_batch("INSERT INTO fts(fts) VALUES('optimize'); VACUUM;")?;
    db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
    Ok(())
}

fn meta_get(db: &Connection, key: &str) -> Result<Option<String>> {
    Ok(db.query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0)).optional()?)
}

fn meta_set(db: &Connection, key: &str, value: &str) -> Result<()> {
    db.execute("INSERT INTO meta(key, value) VALUES(?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value", [key, value])?;
    Ok(())
}

fn check_size(text: &str) -> Result<()> {
    if text.len() > MAX_TEXT { Err(Error::TooLarge) } else { Ok(()) }
}

const COLUMNS: &str =
    "id, uid, title, excerpt, kind, category, color, favorite, state, protected, details IS NOT NULL, created, updated, rev";

fn note_from(r: &rusqlite::Row) -> rusqlite::Result<(i64, Note)> {
    Ok((
        r.get(0)?,
        Note {
            id: r.get(1)?,
            title: r.get(2)?,
            excerpt: r.get(3)?,
            kind: r.get(4)?,
            category: r.get(5)?,
            color: r.get(6)?,
            favorite: r.get(7)?,
            state: State::from_db(r.get(8)?),
            protected: r.get(9)?,
            hidden: r.get(10)?,
            tags: Vec::new(),
            inline_tags: Vec::new(),
            created: r.get(11)?,
            updated: r.get(12)?,
            rev: r.get(13)?,
        },
    ))
}

/// Fills in the hidden details of a note while protected notes are unlocked.
fn reveal(note: &mut Note, rowid: i64, vault: Option<&Unlocked>) {
    if note.hidden
        && let Some(d) = vault.and_then(|v| v.hidden.get(&rowid))
    {
        note.title.clone_from(&d.title);
        note.category.clone_from(&d.category);
        note.tags.clone_from(&d.tags);
    }
}

fn load(db: &Connection, vault: Option<&Unlocked>, id: &str) -> Result<Row> {
    let mut row = db
        .query_row(&format!("SELECT {COLUMNS}, body, sealed FROM note WHERE uid = ?1"), [id], |r| {
            let (rowid, note) = note_from(r)?;
            Ok(Row { rowid, note, body: r.get(14)?, sealed: r.get(15)? })
        })
        .optional()?
        .ok_or(Error::NotFound)?;
    let mut q = db.prepare_cached("SELECT name, inline FROM tag WHERE note = ?1 ORDER BY name")?;
    for tag in q.query_map([row.rowid], |r| Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?)))? {
        let (name, inline) = tag?;
        if inline {
            row.note.inline_tags.push(name.clone());
        }
        row.note.tags.push(name);
    }
    reveal(&mut row.note, row.rowid, vault);
    Ok(row)
}

fn note_context(id: &str) -> String {
    format!("note:{id}")
}

fn version_context(version: i64, id: &str) -> String {
    format!("version:{id}:{version}")
}

fn text_of(row: &Row, vault: Option<&Unlocked>) -> Result<String> {
    if let Some(body) = &row.body {
        return Ok(body.clone());
    }
    let vault = vault.ok_or(Error::Locked)?;
    let plain = crypto::open(&vault.key, &note_context(&row.note.id), row.sealed.as_deref().ok_or(Error::Damaged)?)?;
    Ok(std::str::from_utf8(&plain).map_err(|_| Error::Damaged)?.to_owned())
}

/// Adds a note. A protected one is encrypted before it reaches the file. Returns its identifier and, when they
/// are hidden, its details.
fn insert(db: &Connection, vault: Option<&Unlocked>, new: &Import) -> Result<(String, Option<(i64, Details)>)> {
    let vault = if new.protected { Some(vault.ok_or(Error::Locked)?) } else { None };
    let mut texts: Vec<String> = std::iter::once(&new.text).chain(new.versions.iter().map(|v| &v.1)).cloned().collect();
    for file in &new.files {
        let id = files::add(db, vault, &file.name, &file.data)?;
        for text in &mut texts {
            *text = text.replace(&format!("{FILE_SCHEME}{}", file.key), &format!("{FILE_SCHEME}{id}"));
        }
    }
    let text = texts.remove(0);
    check_size(&text)?;
    let id = new_id();
    let f = facts(&text);
    let category = labels::category(db, &new.category)?;
    let mut tags: Vec<String> = new.tags.iter().map(|t| clean_tag(t)).filter(|t| !t.is_empty()).collect();
    tags.sort();
    tags.dedup();
    let hide = vault.is_some() && vault::hides_details(db)?;
    let (title, label) = if hide { ("", "") } else { (f.title.as_str(), category.as_str()) };
    let details = Details { title: f.title.clone(), category: category.clone(), tags: if hide { tags.clone() } else { Vec::new() } };
    let (body, sealed) = match vault {
        Some(vault) => (None, Some(crypto::seal(&vault.key, &note_context(&id), text.as_bytes()))),
        None => (Some(&text), None),
    };
    let (excerpt, kind) = if vault.is_some() { ("", "notes") } else { (f.excerpt.as_str(), f.kind) };
    db.execute(
        "INSERT INTO note(uid, title, title_key, excerpt, kind, category, color, favorite, state, protected, body, sealed, created, updated, rev)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, 1)",
        params![
            id,
            title,
            title_key(title),
            excerpt,
            kind,
            label,
            new.color,
            new.favorite,
            new.state as i64,
            vault.is_some(),
            body,
            sealed,
            new.created,
            new.updated
        ],
    )?;
    let rowid = db.last_insert_rowid();
    let learned = match vault {
        Some(vault) if hide => {
            vault::seal_details(db, vault, rowid, &id, &details)?;
            Some((rowid, details))
        }
        Some(_) => None,
        None => {
            write_derived(db, rowid, &f)?;
            None
        }
    };
    if !hide {
        for tag in &tags {
            add_tag(db, rowid, tag)?;
        }
    }
    let row = load(db, None, &id)?;
    for ((at, _), text) in new.versions.iter().zip(&texts) {
        // Versions of a protected note are written with a placeholder first: `store_version` needs their number.
        db.execute("INSERT INTO version(note, at, body) VALUES(?1, ?2, '')", params![rowid, at])?;
        store_version(db, vault, &row, db.last_insert_rowid(), text)?;
        link_files(db, rowid, &facts(text).files)?;
    }
    link_files(db, rowid, &f.files)?;
    index(db, &row)?;
    Ok((id, learned))
}

/// Remembers which attachments a note uses, so they live as long as the note and its versions.
fn link_files(db: &Connection, rowid: i64, files: &[String]) -> Result<()> {
    for file in files {
        db.execute("INSERT OR IGNORE INTO file_ref(note, file) SELECT ?1, uid FROM file WHERE uid = ?2", params![rowid, file])?;
    }
    Ok(())
}

/// Stores a new text and everything derived from it. The caller owns the transaction and, after the commit,
/// adds the returned details to the unlocked ones.
fn write_text(db: &Connection, vault: Option<&Unlocked>, row: &Row, text: &str, at: i64) -> Result<Option<(i64, Details)>> {
    let f = facts(text);
    let mut changed = None;
    if row.note.protected {
        let vault = vault.ok_or(Error::Locked)?;
        let sealed = crypto::seal(&vault.key, &note_context(&row.note.id), text.as_bytes());
        db.execute("UPDATE note SET sealed = ?2, updated = ?3, rev = rev + 1 WHERE id = ?1", params![row.rowid, sealed, at])?;
        if row.note.hidden {
            let mut d = vault.hidden.get(&row.rowid).cloned().ok_or(Error::Damaged)?;
            if d.title != f.title {
                d.title = f.title;
                vault::seal_details(db, vault, row.rowid, &row.note.id, &d)?;
                changed = Some((row.rowid, d));
            }
        } else {
            db.execute("UPDATE note SET title = ?2, title_key = ?3 WHERE id = ?1", params![row.rowid, f.title, title_key(&f.title)])?;
        }
    } else {
        db.execute(
            "UPDATE note SET body = ?2, updated = ?3, rev = rev + 1, title = ?4, title_key = ?5, excerpt = ?6, kind = ?7 WHERE id = ?1",
            params![row.rowid, text, at, f.title, title_key(&f.title), f.excerpt, f.kind],
        )?;
        write_derived(db, row.rowid, &f)?;
    }
    link_files(db, row.rowid, &f.files)?;
    index(db, &load(db, None, &row.note.id)?)?;
    Ok(changed)
}

/// Tags and links found in the text. Protected notes never store them, because they reveal the content.
fn write_derived(db: &Connection, rowid: i64, f: &Facts) -> Result<()> {
    db.execute("DELETE FROM tag WHERE note = ?1 AND inline = 1", [rowid])?;
    for tag in &f.tags {
        db.execute("INSERT OR IGNORE INTO tag(note, name, inline) VALUES(?1, ?2, 1)", params![rowid, tag])?;
    }
    db.execute("DELETE FROM link WHERE note = ?1", [rowid])?;
    for link in &f.links {
        db.execute("INSERT OR IGNORE INTO link(note, target) VALUES(?1, ?2)", params![rowid, title_key(link)])?;
    }
    Ok(())
}

fn add_tag(db: &Connection, rowid: i64, tag: &str) -> Result<()> {
    let tag = clean_tag(tag);
    if !tag.is_empty() {
        db.execute("INSERT INTO tag(note, name, inline) VALUES(?1, ?2, 0) ON CONFLICT DO UPDATE SET inline = 0", params![rowid, tag])?;
    }
    Ok(())
}

/// Updates the search index with what is stored in the clear.
fn index(db: &Connection, row: &Row) -> Result<()> {
    db.execute("DELETE FROM fts WHERE rowid = ?1", [row.rowid])?;
    if !row.note.hidden {
        let labels = format!("{} {}", row.note.category, row.note.tags.join(" "));
        db.execute(
            "INSERT INTO fts(rowid, title, labels, body) VALUES(?1, ?2, ?3, ?4)",
            params![row.rowid, row.note.title, labels, row.body.as_deref().unwrap_or_default()],
        )?;
    }
    Ok(())
}

fn keep_version(db: &Connection, vault: Option<&Unlocked>, row: &Row, text: &str) -> Result<()> {
    if text.trim().trim_start_matches('#').trim().is_empty() {
        return Ok(());
    }
    db.execute("INSERT INTO version(note, at, body) VALUES(?1, ?2, '')", params![row.rowid, row.note.updated])?;
    store_version(db, vault, row, db.last_insert_rowid(), text)?;
    db.execute(
        "DELETE FROM version WHERE note = ?1 AND id NOT IN (SELECT id FROM version WHERE note = ?1 ORDER BY at DESC, id DESC LIMIT ?2)",
        params![row.rowid, VERSIONS_KEPT],
    )?;
    Ok(())
}

fn store_version(db: &Connection, vault: Option<&Unlocked>, row: &Row, version: i64, text: &str) -> Result<()> {
    if row.note.protected {
        let sealed = crypto::seal(&vault.ok_or(Error::Locked)?.key, &version_context(version, &row.note.id), text.as_bytes());
        db.execute("UPDATE version SET body = NULL, sealed = ?2 WHERE id = ?1", params![version, sealed])?;
    } else {
        db.execute("UPDATE version SET body = ?2, sealed = NULL WHERE id = ?1", params![version, text])?;
    }
    Ok(())
}

fn version_text(db: &Connection, vault: Option<&Unlocked>, rowid: i64, version: i64) -> Result<String> {
    let (id, body, sealed): (String, Option<String>, Option<Vec<u8>>) = db
        .query_row(
            "SELECT n.uid, v.body, v.sealed FROM version v JOIN note n ON n.id = v.note WHERE v.id = ?1 AND v.note = ?2",
            [version, rowid],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or(Error::NotFound)?;
    if let Some(body) = body {
        return Ok(body);
    }
    let plain = crypto::open(&vault.ok_or(Error::Locked)?.key, &version_context(version, &id), &sealed.ok_or(Error::Damaged)?)?;
    Ok(std::str::from_utf8(&plain).map_err(|_| Error::Damaged)?.to_owned())
}
