//! One-time import of the archive written by the previous Markdown MkII (`notes.db`, or its ZIP backup).
//! The old file is only read, through a temporary copy.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, Payload},
};
use pbkdf2::pbkdf2_hmac;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use ts_rs::TS;
use zeroize::Zeroizing;

use crate::{
    Error, Result,
    crypto::Key,
    markdown::{facts, title_key, with_title},
    store::{Import, ImportFile, State, Store, new_id},
    transfer::ImportReport,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct OldArchive {
    pub notes: usize,
    pub protected: usize,
}

/// The copy of the old archive, deleted when this is dropped.
pub struct Legacy {
    db: Option<Connection>,
    dir: PathBuf,
}

impl Drop for Legacy {
    fn drop(&mut self) {
        self.db = None;
        let _ = fs::remove_dir_all(&self.dir);
    }
}

const COLORS: [&str; 9] = ["", "rosso", "arancio", "giallo", "verde", "turchese", "blu", "viola", "rosa"];

struct Keys {
    archive: String,
    master: Key,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct Metadata {
    title: String,
    favorite: bool,
    color: usize,
    category: Option<String>,
    tags: Vec<String>,
    attachment_aliases: Option<HashMap<String, String>>,
}

/// AES-256-GCM record: format, nonce (12), tag (16), ciphertext. Format 2 adds a length and zero padding.
fn decrypt(key: &[u8; 32], archive: &str, context: &str, record: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    let (format, nonce, tag, sealed) = match record {
        [format @ (1 | 2), rest @ ..] if rest.len() >= 28 => (*format, &rest[..12], &rest[12..28], &rest[28..]),
        _ => return Err(Error::Damaged),
    };
    let aad = format!("MarkdownMkII:1:{archive}:{context}{}", if format == 2 { ":padded" } else { "" });
    let mut message = sealed.to_vec();
    message.extend_from_slice(tag);
    let nonce: [u8; 12] = nonce.try_into().map_err(|_| Error::Damaged)?;
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| Error::Damaged)?;
    let plain = cipher.decrypt(&Nonce::from(nonce), Payload { msg: &message, aad: aad.as_bytes() }).map_err(|_| Error::Damaged)?;
    let plain = Zeroizing::new(plain);
    if format == 1 {
        return Ok(plain);
    }
    let size = plain.get(..4).and_then(|b| b.try_into().ok()).map(i32::from_le_bytes).and_then(|n| usize::try_from(n).ok());
    let value = size.and_then(|n| plain.get(4..4 + n)).ok_or(Error::Damaged)?;
    Ok(Zeroizing::new(value.to_vec()))
}

fn decrypt_key(key: &[u8; 32], archive: &str, context: &str, record: &[u8]) -> Result<Key> {
    let plain = decrypt(key, archive, context, record)?;
    Ok(Zeroizing::new(plain.as_slice().try_into().map_err(|_| Error::Damaged)?))
}

fn decrypt_text(key: &[u8; 32], archive: &str, context: &str, record: &[u8]) -> Result<String> {
    Ok(std::str::from_utf8(&decrypt(key, archive, context, record)?).map_err(|_| Error::Damaged)?.to_owned())
}

struct OldNote {
    id: String,
    title: String,
    text: String,
    created: i64,
    modified: i64,
    version: i64,
    favorite: bool,
    color: usize,
    category: Option<String>,
    state: State,
    protected: bool,
    cipher: Option<Vec<u8>>,
    metadata: Option<Vec<u8>>,
    wrapped: Option<Vec<u8>>,
}

impl Legacy {
    /// `work` is a private folder of the app where the copy can stay for a moment.
    pub fn open(source: &Path, work: &Path) -> Result<Self> {
        let dir = work.join(format!("import-{}", new_id()));
        fs::create_dir_all(&dir)?;
        let mut legacy = Legacy { db: None, dir };
        let copy = legacy.dir.join("notes.db");
        let mut magic = [0; 4];
        std::io::Read::read_exact(&mut fs::File::open(source)?, &mut magic).map_err(|_| Error::Unsupported)?;
        if magic.starts_with(b"PK") {
            let mut zip = zip::ZipArchive::new(fs::File::open(source)?).map_err(|_| Error::Unsupported)?;
            let mut entry = zip.by_name("notes.db").map_err(|_| Error::Unsupported)?;
            std::io::copy(&mut entry, &mut fs::File::create(&copy)?)?;
        } else if &magic == b"SQLi" {
            fs::copy(source, &copy)?;
            // Changes the old app had not merged yet into the main file.
            let mut log = source.as_os_str().to_owned();
            log.push("-wal");
            if Path::new(&log).exists() {
                fs::copy(&log, legacy.dir.join("notes.db-wal"))?;
            }
        } else {
            return Err(Error::Unsupported);
        }
        let db = Connection::open(&copy)?;
        let version: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0)).map_err(|_| Error::Unsupported)?;
        let known: i64 =
            db.query_row("SELECT count(*) FROM sqlite_schema WHERE name IN ('Notes', 'NoteTags', 'Revisions', 'Attachments')", [], |r| {
                r.get(0)
            })?;
        if !(1..=3).contains(&version) || known != 4 {
            return Err(Error::Unsupported);
        }
        legacy.db = Some(db);
        Ok(legacy)
    }

    fn db(&self) -> Result<&Connection> {
        self.db.as_ref().ok_or(Error::Unsupported)
    }

    pub fn summary(&self) -> Result<OldArchive> {
        let (notes, protected) = self
            .db()?
            .query_row("SELECT count(*), coalesce(sum(Protected), 0) FROM Notes", [], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?;
        Ok(OldArchive { notes: notes as usize, protected: protected as usize })
    }

    /// Checks the old password, or the old recovery code.
    fn keys(&self, secret: &str) -> Result<Keys> {
        type Wrapped = (String, Option<Vec<u8>>, Option<u32>, Option<Vec<u8>>, Option<Vec<u8>>);
        let (archive, salt, rounds, password, recovery): Wrapped = self
            .db()?
            .query_row("SELECT ArchiveId, Salt, Iterations, PasswordKey, RecoveryKey FROM Protection WHERE Id = 1", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })
            .optional()?
            .ok_or(Error::NoVault)?;
        let digits: String = secret.chars().filter(char::is_ascii_hexdigit).collect();
        if let (64, Some(recovery)) = (digits.len(), recovery) {
            let mut key = Zeroizing::new([0u8; 32]);
            for (i, byte) in key.iter_mut().enumerate() {
                *byte = u8::from_str_radix(&digits[i * 2..i * 2 + 2], 16).map_err(|_| Error::WrongSecret)?;
            }
            if let Ok(master) = decrypt_key(&key, &archive, "vault:recovery", &recovery) {
                return Ok(Keys { archive, master });
            }
        }
        let (Some(salt), Some(rounds @ 100_000..=10_000_000), Some(password)) = (salt, rounds, password) else {
            return Err(Error::Damaged);
        };
        let mut key = Zeroizing::new([0u8; 32]);
        pbkdf2_hmac::<Sha256>(secret.as_bytes(), &salt, rounds, &mut key[..]);
        let master = decrypt_key(&key, &archive, "vault:password", &password).map_err(|_| Error::WrongSecret)?;
        Ok(Keys { archive, master })
    }

    fn notes(&self) -> Result<Vec<OldNote>> {
        let mut q = self.db()?.prepare(
            "SELECT n.Id, n.Title, n.Markdown, n.Created, n.Modified, n.Version, n.Favorite, n.Color, c.Name, n.Archived, n.Trashed, n.Protected,
             n.Cipher, n.Metadata, n.WrappedKey FROM Notes n LEFT JOIN Categories c ON c.Id = n.CategoryId ORDER BY n.Modified",
        )?;
        let rows = q.query_map([], |r| {
            Ok(OldNote {
                id: r.get(0)?,
                title: r.get(1)?,
                text: r.get(2)?,
                created: r.get(3)?,
                modified: r.get(4)?,
                version: r.get(5)?,
                favorite: r.get(6)?,
                color: r.get::<_, u8>(7)?.into(),
                category: r.get(8)?,
                state: match (r.get(10)?, r.get(9)?) {
                    (true, _) => State::Trash,
                    (_, true) => State::Archived,
                    _ => State::Live,
                },
                protected: r.get(11)?,
                cipher: r.get(12)?,
                metadata: r.get(13)?,
                wrapped: r.get(14)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    fn convert(&self, old: OldNote, keys: Option<&Keys>) -> Result<Import> {
        let db = self.db()?;
        let id = &old.id;
        let mut meta =
            Metadata { title: old.title, favorite: old.favorite, color: old.color, category: old.category, ..Default::default() };
        let mut text = old.text;
        let key = match keys {
            Some(k) if old.protected => {
                let key = decrypt_key(&k.master, &k.archive, &format!("{id}:key"), &old.wrapped.ok_or(Error::Damaged)?)?;
                let body = old.cipher.ok_or(Error::Damaged)?;
                text = decrypt_text(&key, &k.archive, &format!("{id}:body:{}", old.version), &body)
                    .or_else(|_| decrypt_text(&key, &k.archive, &format!("{id}:body"), &body))?;
                if let Some(sealed) = old.metadata {
                    meta = serde_json::from_slice(&decrypt(&key, &k.archive, &format!("{id}:metadata"), &sealed)?)?;
                }
                Some((key, k.archive.as_str()))
            }
            None if old.protected => return Err(Error::Locked),
            _ => {
                let mut q = db.prepare("SELECT t.Name FROM NoteTags n JOIN Tags t ON t.Id = n.TagId WHERE n.NoteId = ?1")?;
                meta.tags = q.query_map([id], |r| r.get(0))?.collect::<Result<_, _>>()?;
                None
            }
        };
        let open = |context: String, sealed: Option<Vec<u8>>, plain: String| match (&key, sealed) {
            (Some((key, archive)), Some(sealed)) => decrypt_text(key, archive, &context, &sealed),
            _ => Ok(plain),
        };

        let mut versions = Vec::new();
        let mut q = db.prepare("SELECT Id, Created, Markdown, Cipher FROM Revisions WHERE NoteId = ?1 ORDER BY Created, Id")?;
        let mut rows = q.query([id])?;
        while let Some(r) = rows.next()? {
            let (revision, at): (i64, i64) = (r.get(0)?, r.get(1)?);
            // An unreadable old version is not a reason to lose the note.
            if let Ok(old) = open(format!("{id}:revision:{revision}"), r.get(3)?, r.get(2)?)
                && old != text
                && versions.last().is_none_or(|(_, last)| *last != old)
            {
                versions.push((at, old));
            }
        }

        let aliases = meta.attachment_aliases.take().unwrap_or_default();
        let mut files: Vec<ImportFile> = Vec::new();
        for used in std::iter::once(&text).chain(versions.iter().map(|v| &v.1)).flat_map(|t| facts(t).files) {
            if files.iter().any(|f| f.key == used) {
                continue;
            }
            let real = aliases.get(&used).unwrap_or(&used);
            let row = db
                .query_row("SELECT Name, Data, OwnerId, CipherName FROM Attachments WHERE Id = ?1", [real], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, Option<Vec<u8>>>(3)?))
                })
                .optional()?;
            let Some((name, data, owner, sealed_name)) = row else { continue };
            let (name, data) = match (&key, owner) {
                (Some((key, archive)), Some(owner)) => {
                    let Ok(data) = decrypt(key, archive, &format!("{owner}:asset:{real}"), &data) else { continue };
                    (open(format!("{owner}:asset-name:{real}"), sealed_name, name)?, data.to_vec())
                }
                (None, Some(_)) => continue,
                _ => (name, data),
            };
            files.push(ImportFile { key: used, name, data });
        }

        // The old title was apart from the text: where they differ it becomes the first line.
        let renamed = title_key(&facts(&text).title) != title_key(&meta.title) && !meta.title.trim().is_empty();
        if renamed {
            text = with_title(&text, &meta.title);
            for (_, old) in &mut versions {
                *old = with_title(old, &meta.title);
            }
        }
        let inline = facts(&text).tags;
        Ok(Import {
            category: meta.category.unwrap_or_default(),
            tags: meta.tags.into_iter().filter(|t| !inline.contains(&crate::markdown::clean_tag(t))).collect(),
            color: COLORS.get(meta.color).copied().unwrap_or_default().to_owned(),
            favorite: meta.favorite,
            state: old.state,
            protected: old.protected,
            created: old.created,
            updated: old.modified,
            text,
            versions,
            files,
        })
    }

    /// Adds every note to the new archive. Without `secret` the protected ones are left out and reported.
    pub fn import(&self, store: &mut Store, secret: Option<&str>) -> Result<ImportReport> {
        let keys = secret.map(|s| self.keys(s)).transpose()?;
        if keys.is_some() && !store.vault_status()?.unlocked {
            return Err(Error::Locked);
        }
        let mut failed = Vec::new();
        let notes = self.notes()?;
        let (added, known) = store.import(notes.into_iter().filter_map(|note| {
            let name = if note.title.is_empty() { note.id.clone() } else { note.title.clone() };
            self.convert(note, keys.as_ref()).map_err(|_| failed.push(name)).ok()
        }))?;
        Ok(ImportReport { added, known, failed })
    }
}

/// Files left over by an import that was interrupted.
pub fn clean_up(work: &Path) {
    for entry in fs::read_dir(work).into_iter().flatten().flatten() {
        let path = entry.path();
        if entry.file_name().to_string_lossy().starts_with("import-") {
            let _ = if path.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/old-archive.db");
    const OLD_HIDDEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/old-archive-hidden.db");
    /// Test data made by the previous program.
    const PASSWORD: &str = "Una frase lunga 42!";
    const CODE: &str = "20FCE0BD-A5D06544-7E1C5545-C29B3DD8-FD1FF7FB-E9C3A750-6361CD86-6AD5C960";

    fn open() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("notes.mkii")).unwrap();
        (dir, store)
    }

    #[test]
    fn plain_notes_arrive_with_everything() {
        let (dir, mut store) = open();
        let old = Legacy::open(Path::new(OLD), dir.path()).unwrap();
        assert_eq!(old.summary().unwrap(), OldArchive { notes: 4, protected: 1 });
        let report = old.import(&mut store, None).unwrap();
        assert_eq!((report.added, report.known, report.failed), (3, 0, vec!["Segreta".to_owned()]));
        drop(old);
        assert_eq!(fs::read_dir(dir.path()).unwrap().filter(|e| e.as_ref().unwrap().path().is_dir()).count(), 0, "the copy is gone");

        let notes = store.catalog().unwrap();
        let note = |t: &str| notes.iter().find(|n| n.title == t).unwrap_or_else(|| panic!("{t}"));
        let spesa = note("Spesa");
        assert_eq!((spesa.category.as_str(), spesa.color.as_str(), spesa.favorite, spesa.state), ("Casa", "verde", true, State::Live));
        assert_eq!(
            (spesa.tags.clone(), spesa.inline_tags.clone()),
            (vec!["casa-nuova".to_owned(), "cibo".into()], vec!["cibo".to_owned()])
        );
        let text = store.read(&spesa.id).unwrap().text;
        assert!(text.starts_with("# Spesa\n\nPane, latte e uova #cibo"), "{text}");
        assert_eq!(store.file(&facts(&text).files[0]).unwrap().1, b"contenuto");
        let versions = store.versions(&spesa.id).unwrap();
        assert_eq!(versions.len(), 1);
        assert_eq!(store.version_text(&spesa.id, versions[0].id).unwrap(), "# Spesa\n\nPane e latte #cibo\n\nVedi [[Segreta]]");
        assert_eq!(note("Titolo").state, State::Trash);
        assert_eq!(store.read(&note("Titolo").id).unwrap().text, "# Titolo\n\ntesto", "a title already in the text is not repeated");
        assert_eq!(note("Altro nome").state, State::Archived);
        assert_eq!(store.read(&note("Altro nome").id).unwrap().text, "# Altro nome\n\n# Intestazione diversa\n\ntesto");
    }

    #[test]
    fn protected_notes_stay_protected() {
        for (file, secret) in [(OLD, PASSWORD), (OLD, CODE), (OLD_HIDDEN, PASSWORD)] {
            let (dir, mut store) = open();
            let old = Legacy::open(Path::new(file), dir.path()).unwrap();
            assert!(matches!(old.import(&mut store, Some("sbagliata")), Err(Error::WrongSecret)));
            assert!(matches!(old.import(&mut store, Some(secret)), Err(Error::Locked)), "the new password comes first");
            store.setup_vault("una password nuova", "").unwrap();
            let report = old.import(&mut store, Some(secret)).unwrap();
            assert_eq!((report.added, report.failed.len()), (4, 0));
            let id = store.find_title("Segreta").unwrap().unwrap();
            let note = store.read(&id).unwrap();
            assert!(note.note.protected);
            assert_eq!(
                (note.note.category.as_str(), note.note.color.as_str(), note.note.tags.as_slice()),
                ("Casa", "rosso", ["riservato".to_owned()].as_slice())
            );
            assert!(note.text.starts_with("# Segreta\n\nsecondo testo [privato](attachment:"), "{}", note.text);
            let (info, data) = store.file(&facts(&note.text).files[0]).unwrap();
            assert_eq!((info.name.as_str(), data.as_slice()), ("privato.txt", b"allegato protetto".as_slice()));
            let version = store.versions(&id).unwrap()[0].id;
            assert_eq!(store.version_text(&id, version).unwrap(), "# Segreta\n\nprimo testo");
            drop(old);
            let raw = fs::read(store.path()).unwrap();
            for word in ["secondo testo", "primo testo", "allegato protetto", "privato.txt"] {
                assert!(!raw.windows(word.len()).any(|w| w == word.as_bytes()), "{word}");
            }
            store.lock();
            assert!(matches!(store.read(&id), Err(Error::Locked)));
        }
    }

    #[test]
    fn other_files_are_refused() {
        let (dir, store) = open();
        assert!(matches!(Legacy::open(store.path(), dir.path()), Err(Error::Unsupported)));
        let text = dir.path().join("x.db");
        fs::write(&text, "non un archivio").unwrap();
        assert!(matches!(Legacy::open(&text, dir.path()), Err(Error::Unsupported)));
    }
}
