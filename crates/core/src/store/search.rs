//! Full-text search. Protected notes are not in the index: while unlocked, they are read one by one.

use rusqlite::params;
use serde::Serialize;
use ts_rs::TS;

use super::{Store, text_of};
use crate::Result;

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Hit {
    pub id: String,
    /// Words around the first match in the text, or empty when only the title matches.
    pub snippet: String,
}

fn words(query: &str) -> Vec<String> {
    query.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(fold).collect()
}

/// Lowercase without the accents of the Latin alphabet, like the tokenizer of the index.
fn fold(text: &str) -> String {
    text.chars().flat_map(char::to_lowercase).map(plain).collect()
}

fn plain(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'ď' => 'd',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
        'ğ' => 'g',
        'ì' | 'í' | 'î' | 'ï' | 'ī' | 'į' => 'i',
        'ľ' | 'ĺ' => 'l',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ō' | 'ő' => 'o',
        'ŕ' | 'ř' => 'r',
        'ś' | 'š' | 'ş' | 'ș' => 's',
        'ť' | 'ţ' | 'ț' => 't',
        'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => 'u',
        'ý' | 'ÿ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        c => c,
    }
}

/// Start of the first word of `text` that begins with one of `words`, as a character position.
fn locate(text: &[char], words: &[String]) -> Option<usize> {
    let folded: Vec<char> = text.iter().map(|c| plain(c.to_lowercase().next().unwrap_or(*c))).collect();
    let starts = |at: usize, word: &str| {
        let mut i = at;
        word.chars().all(|c| {
            i += 1;
            folded.get(i - 1) == Some(&c)
        })
    };
    (0..folded.len()).find(|&i| (i == 0 || !folded[i - 1].is_alphanumeric()) && words.iter().any(|w| starts(i, w)))
}

fn snippet(text: &str, words: &[String]) -> String {
    // Only the beginning of a very long note is searched for the context; the note is found anyway.
    let chars: Vec<char> = text.chars().take(200_000).collect();
    let Some(at) = locate(&chars, words) else { return String::new() };
    let mut from = at.saturating_sub(40);
    while from > 0 && from < at && !chars[from - 1].is_whitespace() {
        from += 1;
    }
    let to = (at + 100).min(chars.len());
    // The signs of Markdown say nothing here.
    let body = chars[from..to]
        .iter()
        .collect::<String>()
        .split_whitespace()
        .map(|w| w.trim_matches(['*', '_', '`', '~', '|', '>']))
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .collect::<Vec<_>>()
        .join(" ");
    format!("{}{body}{}", if from > 0 { "…" } else { "" }, if to < chars.len() { "…" } else { "" })
}

impl Store {
    /// Notes that contain every word of the query, or a word that starts with it. Trash excluded.
    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<Hit>> {
        let words = words(query);
        if words.is_empty() {
            return Ok(Vec::new());
        }
        let expression = words.iter().map(|w| format!("\"{w}\"*")).collect::<Vec<_>>().join(" ");
        let mut q = self.db.prepare_cached(
            "SELECT n.uid, n.title, n.body FROM fts JOIN note n ON n.id = fts.rowid
             WHERE fts MATCH ?1 AND n.state < 2 ORDER BY n.state, bm25(fts, 10.0, 4.0, 1.0), n.updated DESC LIMIT ?2",
        )?;
        let mut hits = Vec::new();
        let mut rows = q.query(params![expression, limit as i64])?;
        while let Some(r) = rows.next()? {
            let body: Option<String> = r.get(2)?;
            hits.push(Hit { id: r.get(0)?, snippet: snippet(body.as_deref().unwrap_or_default(), &words) });
        }
        for row in self.protected_rows()? {
            if hits.len() >= limit {
                break;
            }
            let Ok(text) = text_of(&row, self.vault.as_ref()) else { continue };
            let all: Vec<char> = format!("{} {} {} {text}", row.note.title, row.note.category, row.note.tags.join(" ")).chars().collect();
            let found = words.iter().all(|w| locate(&all, std::slice::from_ref(w)).is_some());
            if found && !hits.iter().any(|h| h.id == row.note.id) {
                hits.push(Hit { snippet: snippet(&text, &words), id: row.note.id });
            }
        }
        Ok(hits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snippets_show_the_match_in_context() {
        let text = format!("{} Perché la città è bella {}", "inizio ".repeat(20), "fine ".repeat(40));
        let s = snippet(&text, &words("citta"));
        assert!(s.contains("Perché la città è bella") && s.starts_with('…') && s.ends_with('…'), "{s}");
        assert_eq!(snippet("altro", &words("citta")), "");
        assert_eq!(snippet("## Voci\n\n| **Pane** | 2 € |", &words("pane")), "Voci Pane 2");
    }

    #[test]
    fn matches_begin_at_the_start_of_a_word() {
        let chars: Vec<char> = "ricasare la casa".chars().collect();
        assert_eq!(locate(&chars, &words("casa")), Some(12));
    }
}
