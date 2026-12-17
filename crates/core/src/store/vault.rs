//! Protected notes: the password, the recovery code, the device key, and the conversion of notes.

use std::collections::HashMap;

use base64::{Engine, engine::general_purpose::STANDARD};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use zeroize::Zeroizing;

use super::{Note, Row, Store, files, index, load, meta_get, meta_set, scrub, store_version, text_of, version_text, write_derived};
use crate::{
    Error, Result,
    crypto::{self, Kdf, Key},
    markdown::{clear_cache, facts, title_key},
};

pub(super) struct Unlocked {
    pub key: Key,
    /// Details of the notes that hide their title, by row.
    pub hidden: HashMap<i64, Details>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct Details {
    pub title: String,
    pub category: String,
    pub tags: Vec<String>,
}

/// The master key, wrapped in every way that can open it.
#[derive(Serialize, Deserialize)]
struct Record {
    kdf: Kdf,
    password: String,
    recovery: String,
    device: Option<String>,
    hide: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct VaultStatus {
    pub configured: bool,
    pub unlocked: bool,
    pub hide_details: bool,
    /// The device can unlock with Windows Hello or with the biometrics of Android.
    pub device: bool,
}

const BY_PASSWORD: &str = "master:password";
const BY_RECOVERY: &str = "master:recovery";
const BY_DEVICE: &str = "master:device";

fn wrap(by: &Key, context: &str, master: &Key) -> String {
    STANDARD.encode(crypto::seal(by, context, &master[..]))
}

fn unwrap(by: &Key, context: &str, wrapped: &str) -> Result<Key> {
    let record = STANDARD.decode(wrapped).map_err(|_| Error::Damaged)?;
    crypto::open_key(by, context, &record).map_err(|_| Error::WrongSecret)
}

fn record(db: &Connection) -> Result<Option<Record>> {
    Ok(match meta_get(db, "vault")? {
        Some(json) => Some(serde_json::from_str(&json).map_err(|_| Error::Damaged)?),
        None => None,
    })
}

pub(super) fn hides_details(db: &Connection) -> Result<bool> {
    Ok(record(db)?.is_some_and(|r| r.hide))
}

fn put(db: &Connection, record: &Record) -> Result<()> {
    meta_set(db, "vault", &serde_json::to_string(record)?)
}

pub(super) fn forget_device(db: &Connection) -> Result<()> {
    if let Some(mut r) = record(db)?
        && r.device.take().is_some()
    {
        put(db, &r)?;
    }
    Ok(())
}

fn details_context(id: &str) -> String {
    format!("details:{id}")
}

pub(super) fn seal_details(db: &Connection, vault: &Unlocked, rowid: i64, id: &str, details: &Details) -> Result<()> {
    let plain = Zeroizing::new(serde_json::to_vec(details)?);
    let sealed = crypto::seal(&vault.key, &details_context(id), &plain);
    db.execute("UPDATE note SET details = ?2 WHERE id = ?1", params![rowid, sealed])?;
    Ok(())
}

fn open_details(db: &Connection, key: &Key) -> Result<HashMap<i64, Details>> {
    let mut q = db.prepare("SELECT id, uid, details FROM note WHERE details IS NOT NULL")?;
    let mut rows = q.query([])?;
    let mut out = HashMap::new();
    while let Some(r) = rows.next()? {
        let (rowid, id, sealed): (i64, String, Vec<u8>) = (r.get(0)?, r.get(1)?, r.get(2)?);
        // One damaged note must not keep the others closed: it stays listed without a title.
        let details = crypto::open(key, &details_context(&id), &sealed).ok().and_then(|plain| serde_json::from_slice(&plain).ok());
        out.insert(rowid, details.unwrap_or_default());
    }
    Ok(out)
}

impl Store {
    pub fn vault_status(&self) -> Result<VaultStatus> {
        let r = record(&self.db)?;
        Ok(VaultStatus {
            configured: r.is_some(),
            unlocked: self.vault.is_some(),
            hide_details: r.as_ref().is_some_and(|r| r.hide),
            device: r.is_some_and(|r| r.device.is_some()),
        })
    }

    /// Drops the keys and everything decrypted with them.
    pub fn lock(&mut self) {
        self.vault = None;
        clear_cache();
    }

    fn open_with(&mut self, key: Key) -> Result<()> {
        let hidden = open_details(&self.db, &key)?;
        self.vault = Some(Unlocked { key, hidden });
        Ok(())
    }

    /// Sets the password and returns the recovery code, which is shown once and never stored.
    pub fn setup_vault(&mut self, password: &str) -> Result<Zeroizing<String>> {
        if record(&self.db)?.is_some() {
            return Err(Error::VaultExists);
        }
        crypto::check_password(password)?;
        let (master, code, kdf) = (crypto::new_key(), crypto::recovery_code(), Kdf::fresh());
        let r = Record {
            password: wrap(&kdf.derive(password)?, BY_PASSWORD, &master),
            recovery: wrap(&crypto::recovery_key(&code)?, BY_RECOVERY, &master),
            kdf,
            device: None,
            hide: false,
        };
        put(&self.db, &r)?;
        self.open_with(master)?;
        Ok(code)
    }

    fn master(&self, password: &str) -> Result<(Record, Key)> {
        let r = record(&self.db)?.ok_or(Error::NoVault)?;
        let key = unwrap(&r.kdf.derive(password)?, BY_PASSWORD, &r.password)?;
        Ok((r, key))
    }

    pub fn unlock(&mut self, password: &str) -> Result<()> {
        let (_, key) = self.master(password)?;
        self.open_with(key)
    }

    pub fn change_password(&mut self, old: &str, new: &str) -> Result<()> {
        let (mut r, key) = self.master(old)?;
        crypto::check_password(new)?;
        r.kdf = Kdf::fresh();
        r.password = wrap(&r.kdf.derive(new)?, BY_PASSWORD, &key);
        put(&self.db, &r)?;
        scrub(&self.db)?;
        self.open_with(key)
    }

    /// Opens with the recovery code and sets a new password. The used code stops working: a new one is returned.
    pub fn recover(&mut self, code: &str, new: &str) -> Result<Zeroizing<String>> {
        let mut r = record(&self.db)?.ok_or(Error::NoVault)?;
        let key = unwrap(&crypto::recovery_key(code)?, BY_RECOVERY, &r.recovery)?;
        crypto::check_password(new)?;
        let fresh = crypto::recovery_code();
        r.kdf = Kdf::fresh();
        r.password = wrap(&r.kdf.derive(new)?, BY_PASSWORD, &key);
        r.recovery = wrap(&crypto::recovery_key(&fresh)?, BY_RECOVERY, &key);
        put(&self.db, &r)?;
        scrub(&self.db)?;
        self.open_with(key)?;
        Ok(fresh)
    }

    pub fn new_recovery_code(&mut self, password: &str) -> Result<Zeroizing<String>> {
        let (mut r, key) = self.master(password)?;
        let code = crypto::recovery_code();
        r.recovery = wrap(&crypto::recovery_key(&code)?, BY_RECOVERY, &key);
        put(&self.db, &r)?;
        scrub(&self.db)?;
        Ok(code)
    }

    /// Prepares the unlock without a password. The returned key goes into the secure storage of the device.
    pub fn enable_device(&mut self) -> Result<Zeroizing<String>> {
        let vault = self.vault.as_ref().ok_or(Error::Locked)?;
        let key = crypto::new_key();
        let mut r = record(&self.db)?.ok_or(Error::NoVault)?;
        r.device = Some(wrap(&key, BY_DEVICE, &vault.key));
        put(&self.db, &r)?;
        Ok(Zeroizing::new(STANDARD.encode(&key[..])))
    }

    pub fn disable_device(&mut self) -> Result<()> {
        forget_device(&self.db)
    }

    pub fn unlock_device(&mut self, key: &str) -> Result<()> {
        let wrapped = record(&self.db)?.ok_or(Error::NoVault)?.device.ok_or(Error::WrongSecret)?;
        let bytes = Zeroizing::new(STANDARD.decode(key).map_err(|_| Error::WrongSecret)?);
        let key: Key = Zeroizing::new(bytes.as_slice().try_into().map_err(|_| Error::WrongSecret)?);
        let master = unwrap(&key, BY_DEVICE, &wrapped)?;
        self.open_with(master)
    }

    /// Hides or shows title, category and tags of the protected notes while they are locked.
    pub fn set_hide_details(&mut self, hide: bool) -> Result<()> {
        let vault = self.vault.as_mut().ok_or(Error::Locked)?;
        let tx = self.db.transaction()?;
        let mut r = record(&tx)?.ok_or(Error::NoVault)?;
        let ids = {
            let mut q = tx.prepare("SELECT uid FROM note WHERE protected = 1")?;
            q.query_map([], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?
        };
        for id in ids {
            let row = load(&tx, Some(vault), &id)?;
            if hide { hide_one(&tx, vault, &row)? } else { show_one(&tx, vault, &row)? }
        }
        r.hide = hide;
        put(&tx, &r)?;
        tx.commit()?;
        vault.hidden = open_details(&self.db, &vault.key)?;
        scrub(&self.db)
    }

    /// Encrypts or decrypts notes with their versions and attachments, all or none.
    pub fn protect(&mut self, ids: &[String], on: bool) -> Result<Vec<Note>> {
        let vault = self.vault.as_mut().ok_or(Error::Locked)?;
        let tx = self.db.transaction()?;
        let hide = record(&tx)?.ok_or(Error::NoVault)?.hide;
        for id in ids {
            let row = load(&tx, Some(vault), id)?;
            if row.note.protected != on {
                if on { seal_note(&tx, vault, &row, hide)? } else { open_note(&tx, vault, &row)? }
            }
        }
        tx.commit()?;
        vault.hidden = open_details(&self.db, &vault.key)?;
        scrub(&self.db)?;
        ids.iter().map(|id| self.note(id)).collect()
    }
}

fn hide_one(db: &Connection, vault: &Unlocked, row: &Row) -> Result<()> {
    if row.note.hidden {
        return Ok(());
    }
    let n = &row.note;
    seal_details(db, vault, row.rowid, &n.id, &Details { title: n.title.clone(), category: n.category.clone(), tags: n.tags.clone() })?;
    db.execute("UPDATE note SET title = '', title_key = '', category = '' WHERE id = ?1", [row.rowid])?;
    db.execute("DELETE FROM tag WHERE note = ?1", [row.rowid])?;
    index(db, &load(db, None, &n.id)?)
}

fn show_one(db: &Connection, vault: &Unlocked, row: &Row) -> Result<()> {
    if !row.note.hidden {
        return Ok(());
    }
    let d = vault.hidden.get(&row.rowid).cloned().unwrap_or_default();
    db.execute(
        "UPDATE note SET title = ?2, title_key = ?3, category = ?4, details = NULL WHERE id = ?1",
        params![row.rowid, d.title, title_key(&d.title), d.category],
    )?;
    for tag in &d.tags {
        super::add_tag(db, row.rowid, tag)?;
    }
    index(db, &load(db, None, &row.note.id)?)
}

fn versions_of(db: &Connection, rowid: i64) -> Result<Vec<i64>> {
    let mut q = db.prepare("SELECT id FROM version WHERE note = ?1")?;
    Ok(q.query_map([rowid], |r| r.get(0))?.collect::<Result<_, _>>()?)
}

fn seal_note(db: &Connection, vault: &Unlocked, row: &Row, hide: bool) -> Result<()> {
    let id = &row.note.id;
    let renamed = files::convert(db, vault, row.rowid, true)?;
    let text = files::rename(&text_of(row, Some(vault))?, &renamed);
    let versions = versions_of(db, row.rowid)?
        .into_iter()
        .map(|v| Ok((v, version_text(db, Some(vault), row.rowid, v)?)))
        .collect::<Result<Vec<_>>>()?;

    let sealed = crypto::seal(&vault.key, &super::note_context(id), text.as_bytes());
    db.execute(
        "UPDATE note SET protected = 1, body = NULL, sealed = ?2, excerpt = '', kind = 'notes', rev = rev + 1 WHERE id = ?1",
        params![row.rowid, sealed],
    )?;
    db.execute("DELETE FROM tag WHERE note = ?1 AND inline = 1", [row.rowid])?;
    db.execute("DELETE FROM link WHERE note = ?1", [row.rowid])?;
    let row = load(db, Some(vault), id)?;
    for (version, text) in versions {
        store_version(db, Some(vault), &row, version, &files::rename(&text, &renamed))?;
    }
    if hide { hide_one(db, vault, &row) } else { index(db, &row) }
}

fn open_note(db: &Connection, vault: &Unlocked, row: &Row) -> Result<()> {
    let id = &row.note.id;
    let renamed = files::convert(db, vault, row.rowid, false)?;
    let text = files::rename(&text_of(row, Some(vault))?, &renamed);
    let versions = versions_of(db, row.rowid)?
        .into_iter()
        .map(|v| Ok((v, version_text(db, Some(vault), row.rowid, v)?)))
        .collect::<Result<Vec<_>>>()?;

    show_one(db, vault, row)?;
    let f = facts(&text);
    db.execute(
        "UPDATE note SET protected = 0, body = ?2, sealed = NULL, title = ?3, title_key = ?4, excerpt = ?5, kind = ?6, rev = rev + 1 WHERE id = ?1",
        params![row.rowid, text, f.title, title_key(&f.title), f.excerpt, f.kind],
    )?;
    write_derived(db, row.rowid, &f)?;
    let row = load(db, None, id)?;
    for (version, text) in versions {
        store_version(db, None, &row, version, &files::rename(&text, &renamed))?;
    }
    index(db, &row)
}
