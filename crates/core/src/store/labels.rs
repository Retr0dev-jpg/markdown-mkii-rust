//! Categories and tags. They exist only as long as a note uses them.

use rusqlite::{Connection, OptionalExtension, params};

use super::{Store, load, now, vault::seal_details, write_text};
use crate::{
    Error, Result,
    markdown::{clean_tag, rename_tag},
};

/// The spelling already in use for this category, or the new one.
pub(super) fn category(db: &Connection, name: &str) -> Result<String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut q = db.prepare_cached("SELECT DISTINCT category FROM note WHERE category <> ''")?;
    for known in q.query_map([], |r| r.get::<_, String>(0))? {
        let known = known?;
        if known.to_lowercase() == name.to_lowercase() {
            return Ok(known);
        }
    }
    Ok(name)
}

impl Store {
    /// Renames a category in every note, or removes it when `to` is empty. Renaming to an existing one merges them.
    pub fn rename_category(&mut self, from: &str, to: &str) -> Result<()> {
        let tx = self.db.transaction()?;
        let to = to.split_whitespace().collect::<Vec<_>>().join(" ");
        // Changing only the case of the name must not find the old spelling.
        let target = if to.to_lowercase() == from.to_lowercase() { to } else { category(&tx, &to)? };
        tx.execute("UPDATE note SET category = ?2 WHERE category = ?1", [from, &target])?;
        let mut changed = Vec::new();
        if let Some(vault) = &self.vault {
            for (rowid, d) in vault.hidden.iter().filter(|(_, d)| d.category == from) {
                let id: String = tx.query_row("SELECT uid FROM note WHERE id = ?1", [rowid], |r| r.get(0))?;
                let mut d = d.clone();
                d.category.clone_from(&target);
                seal_details(&tx, vault, *rowid, &id, &d)?;
                changed.push((*rowid, d));
            }
        }
        let ids = {
            let mut q = tx.prepare("SELECT uid FROM note WHERE category = ?1")?;
            q.query_map([&target], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?
        };
        for id in ids {
            super::index(&tx, &load(&tx, None, &id)?)?;
        }
        tx.commit()?;
        self.learn(changed);
        Ok(())
    }

    /// Renames a tag in details and texts, or removes it when `to` is empty (a word in the text stays, without `#`).
    pub fn rename_tag(&mut self, from: &str, to: &str) -> Result<()> {
        let (from, to) = (clean_tag(from), clean_tag(to));
        if from.is_empty() || from == to {
            return Ok(());
        }
        if !to.is_empty() && !to.starts_with(char::is_alphabetic) {
            return Err(Error::Invalid("a tag starts with a letter".into()));
        }
        let vault = self.vault.as_ref();
        let tx = self.db.transaction()?;
        let users = {
            let mut q = tx.prepare("SELECT n.uid, t.inline FROM tag t JOIN note n ON n.id = t.note WHERE t.name = ?1")?;
            q.query_map([&from], |r| Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?)))?.collect::<Result<Vec<_>, _>>()?
        };
        for (id, inline) in users {
            let row = load(&tx, vault, &id)?;
            if !inline {
                tx.execute("DELETE FROM tag WHERE note = ?1 AND name = ?2", params![row.rowid, from])?;
                super::add_tag(&tx, row.rowid, &to)?;
            }
            match &row.body {
                // A tag can be in the details and in the text of the same note.
                Some(body) if rename_tag(body, &from, &to) != *body => {
                    write_text(&tx, vault, &row, &rename_tag(body, &from, &to), now())?;
                }
                _ => super::index(&tx, &load(&tx, None, &id)?)?,
            }
        }
        let mut changed = Vec::new();
        if let Some(vault) = vault {
            for (rowid, d) in vault.hidden.iter().filter(|(_, d)| d.tags.contains(&from)) {
                let id: Option<String> = tx.query_row("SELECT uid FROM note WHERE id = ?1", [rowid], |r| r.get(0)).optional()?;
                let mut d = d.clone();
                d.tags.retain(|t| *t != from);
                if !to.is_empty() {
                    d.tags.push(to.clone());
                }
                d.tags.sort();
                d.tags.dedup();
                seal_details(&tx, vault, *rowid, &id.ok_or(Error::NotFound)?, &d)?;
                changed.push((*rowid, d));
            }
        }
        tx.commit()?;
        self.learn(changed);
        Ok(())
    }
}
