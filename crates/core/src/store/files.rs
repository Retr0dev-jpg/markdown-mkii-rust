//! Attachments. A note refers to one with `attachment:<id>`; several notes can share it.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use zeroize::Zeroizing;

use super::{Store, load, new_id, now, vault::Unlocked};
use crate::{Error, Result, crypto, markdown::FILE_SCHEME};

pub const MAX_FILE: usize = 100 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FileInfo {
    pub name: String,
    pub mime: String,
}

/// Types the preview shows as pictures. SVG is left out: it can hold scripts.
fn sniff(name: &str, data: &[u8]) -> &'static str {
    match data {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [0xFF, 0xD8, 0xFF, ..] => "image/jpeg",
        [b'G', b'I', b'F', b'8', ..] => "image/gif",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
        [_, _, _, _, b'f', b't', b'y', b'p', b'a', b'v', b'i', b'f', ..] => "image/avif",
        [b'B', b'M', ..] if name.to_ascii_lowercase().ends_with(".bmp") => "image/bmp",
        [b'%', b'P', b'D', b'F', ..] => "application/pdf",
        _ => "application/octet-stream",
    }
}

/// Keeps the last part of a path and drops what file systems refuse.
pub fn clean_name(name: &str) -> String {
    let name = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let name: String = name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*[]".contains(c) { '-' } else { c }).collect();
    let name = name.trim().trim_matches('.').trim();
    if name.is_empty() { "file".into() } else { name.chars().take(120).collect() }
}

fn context(id: &str) -> String {
    format!("file:{id}")
}

fn insert(db: &Connection, vault: Option<&Unlocked>, id: &str, info: &FileInfo, data: &[u8]) -> Result<()> {
    let sql = "INSERT INTO file(uid, name, mime, size, protected, added, data) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)";
    match vault {
        None => db.execute(sql, params![id, info.name, info.mime, data.len() as i64, false, now(), data])?,
        Some(vault) => {
            let mut plain = Zeroizing::new(serde_json::to_vec(info)?);
            plain.reserve_exact(1 + data.len());
            plain.push(b'\n');
            plain.extend_from_slice(data);
            let sealed = crypto::seal(&vault.key, &context(id), &plain);
            db.execute(sql, params![id, "", "", sealed.len() as i64, true, now(), sealed])?
        }
    };
    Ok(())
}

/// Stores a new attachment, encrypted when `vault` is given, and returns its identifier.
pub(super) fn add(db: &Connection, vault: Option<&Unlocked>, name: &str, data: &[u8]) -> Result<String> {
    if data.len() > MAX_FILE {
        return Err(Error::TooLarge);
    }
    let id = new_id();
    insert(db, vault, &id, &FileInfo { name: clean_name(name), mime: sniff(name, data).into() }, data)?;
    Ok(id)
}

pub(super) fn read(db: &Connection, vault: Option<&Unlocked>, id: &str) -> Result<(FileInfo, Vec<u8>)> {
    let (name, mime, protected, data): (String, String, bool, Vec<u8>) = db
        .query_row("SELECT name, mime, protected, data FROM file WHERE uid = ?1", [id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .optional()?
        .ok_or(Error::NotFound)?;
    if !protected {
        return Ok((FileInfo { name, mime }, data));
    }
    let plain = crypto::open(&vault.ok_or(Error::Locked)?.key, &context(id), &data)?;
    let split = plain.iter().position(|b| *b == b'\n').ok_or(Error::Damaged)?;
    Ok((serde_json::from_slice(&plain[..split])?, plain[split + 1..].to_vec()))
}

/// Encrypts or decrypts the attachments of a note. One that another note needs as it is gets copied instead:
/// the result maps the old identifiers to the new ones.
pub(super) fn convert(db: &Connection, vault: &Unlocked, rowid: i64, seal: bool) -> Result<HashMap<String, String>> {
    let ids = {
        let mut q = db.prepare("SELECT f.uid FROM file f JOIN file_ref r ON r.file = f.uid WHERE r.note = ?1 AND f.protected = ?2")?;
        q.query_map(params![rowid, !seal], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?
    };
    let mut renamed = HashMap::new();
    for id in ids {
        let (info, data) = read(db, Some(vault), &id)?;
        let fresh = new_id();
        insert(db, seal.then_some(vault), &fresh, &info, &data)?;
        db.execute("UPDATE file_ref SET file = ?3 WHERE note = ?1 AND file = ?2", params![rowid, id, fresh])?;
        db.execute("DELETE FROM file WHERE uid = ?1 AND uid NOT IN (SELECT file FROM file_ref)", [&id])?;
        renamed.insert(id, fresh);
    }
    Ok(renamed)
}

/// Decrypts where they are the attachments that are still encrypted, when the password goes away.
/// Those that no note uses are deleted: nothing could read them again.
pub(super) fn open_rest(db: &Connection, vault: &Unlocked) -> Result<()> {
    db.execute("DELETE FROM file WHERE protected = 1 AND uid NOT IN (SELECT file FROM file_ref)", [])?;
    let ids = {
        let mut q = db.prepare("SELECT uid FROM file WHERE protected = 1")?;
        q.query_map([], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?
    };
    for id in ids {
        let (info, data) = read(db, Some(vault), &id)?;
        db.execute(
            "UPDATE file SET name = ?2, mime = ?3, size = ?4, protected = 0, data = ?5 WHERE uid = ?1",
            params![id, info.name, info.mime, data.len() as i64, data],
        )?;
    }
    Ok(())
}

pub(super) fn rename(text: &str, renamed: &HashMap<String, String>) -> String {
    let mut text = text.to_owned();
    for (old, new) in renamed {
        text = text.replace(&format!("{FILE_SCHEME}{old}"), &format!("{FILE_SCHEME}{new}"));
    }
    text
}

impl Store {
    /// Adds a file to a note and returns the Markdown that shows it.
    pub fn attach(&mut self, note: &str, name: &str, data: &[u8]) -> Result<String> {
        let vault = self.vault.as_ref();
        let tx = self.db.transaction()?;
        let row = load(&tx, vault, note)?;
        let id = if row.note.protected { add(&tx, Some(vault.ok_or(Error::Locked)?), name, data)? } else { add(&tx, None, name, data)? };
        let info = read(&tx, vault, &id)?.0;
        tx.execute("INSERT INTO file_ref(note, file) VALUES(?1, ?2)", params![row.rowid, id])?;
        tx.commit()?;
        let picture = if info.mime.starts_with("image/") { "!" } else { "" };
        Ok(format!("{picture}[{}]({FILE_SCHEME}{id})", info.name))
    }

    pub fn file(&self, id: &str) -> Result<(FileInfo, Vec<u8>)> {
        read(&self.db, self.vault.as_ref(), id)
    }

    /// Whether the preview can show this attachment now.
    pub fn file_available(&self, id: &str) -> bool {
        let protected = self.db.query_row("SELECT protected FROM file WHERE uid = ?1", [id], |r| r.get::<_, bool>(0));
        protected.is_ok_and(|p| !p || self.vault.is_some())
    }
}
