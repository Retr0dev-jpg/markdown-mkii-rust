//! Markdown: one parser configuration, shared by the preview, the list of notes and the export.

mod code;
mod figures;
mod html;
pub mod theme;

use comrak::{
    Arena, Options,
    nodes::{AstNode, NodeValue},
    parse_document,
};
use serde::Serialize;
use ts_rs::TS;

pub use figures::{clear_cache, diagram_svg};
pub use html::{Lang, RenderOptions, escaped, render, safe_url};

pub(crate) fn options() -> Options<'static> {
    let mut o = Options::default();
    let e = &mut o.extension;
    e.strikethrough = true;
    e.table = true;
    e.autolink = true;
    e.tasklist = true;
    e.footnotes = true;
    e.front_matter_delimiter = Some("---".into());
    e.ofm_callouts = true;
    e.math_dollars = true;
    e.math_dollars_block = true;
    e.wikilinks_title_after_pipe = true;
    e.highlight = true;
    o.parse.relaxed_tasklist_matching = true;
    o
}

/// All the text below a node, without markup. Iterative, so nesting depth does not matter.
pub(crate) fn text_of<'a>(node: &'a AstNode<'a>) -> String {
    let mut out = String::new();
    for n in node.descendants() {
        match &n.data.borrow().value {
            NodeValue::Text(t) => out.push_str(t),
            NodeValue::Code(c) => out.push_str(&c.literal),
            NodeValue::Math(m) => out.push_str(m.literal.trim()),
            NodeValue::SoftBreak | NodeValue::LineBreak => out.push(' '),
            _ => {}
        }
    }
    out
}

fn clip(text: &str, max: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match text.char_indices().nth(max) {
        Some((i, _)) => format!("{}…", text[..i].trim_end()),
        None => text,
    }
}

/// Titles and links are compared ignoring case and repeated spaces.
pub fn title_key(title: &str) -> String {
    title.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// The address of a heading, as written by common Markdown tools. Applying it twice changes nothing.
pub fn slug(heading: &str) -> String {
    heading
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            c if c.is_alphanumeric() || c == '_' || c == '-' => Some(c),
            c if c.is_whitespace() => Some('-'),
            _ => None,
        })
        .collect()
}

/// `Note#Heading` points to a heading of `Note`.
pub fn link_title(target: &str) -> &str {
    let title = target.split_once('#').map_or(target, |(note, _)| note);
    title.trim()
}

/// Inline tags start with a letter, so `#1` and `C#` stay text.
pub(crate) fn find_tags(text: &str, at_start: bool) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut before = if at_start { None } else { Some('x') };
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let opens = c == '#' && before.is_none_or(|b| b.is_whitespace() || matches!(b, '(' | '[' | ',' | ';' | '"' | '\''));
        before = Some(c);
        if !opens || !chars.peek().is_some_and(|(_, n)| n.is_alphabetic()) {
            continue;
        }
        let mut end = i + 1;
        while let Some(&(j, n)) = chars.peek() {
            if !(n.is_alphanumeric() || matches!(n, '-' | '_' | '/')) {
                break;
            }
            end = j + n.len_utf8();
            before = Some(n);
            chars.next();
        }
        out.push((i, end));
    }
    out
}

pub(crate) fn tag_can_start<'a>(node: &'a AstNode<'a>) -> bool {
    node.previous_sibling().is_none_or(|p| matches!(p.data.borrow().value, NodeValue::SoftBreak | NodeValue::LineBreak))
}

/// What the archive keeps about a note besides its text.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Facts {
    pub title: String,
    pub excerpt: String,
    pub kind: &'static str,
    pub tags: Vec<String>,
    /// Titles written between double brackets.
    pub links: Vec<String>,
    /// Attachment identifiers used by the text.
    pub files: Vec<String>,
}

pub const FILE_SCHEME: &str = "attachment:";

pub fn facts(text: &str) -> Facts {
    let arena = Arena::new();
    let root = parse_document(&arena, text, &options());
    let mut f = Facts { kind: "notes", ..Default::default() };
    let (mut heading, mut first, mut front) = (None, None, None);
    let mut excerpts: Vec<String> = Vec::new();
    let (mut tasks, mut blocks, mut math, mut table, mut diagram, mut code) = (0, 0, 0, 0, 0, 0);

    for node in root.descendants() {
        let data = node.data.borrow();
        match &data.value {
            NodeValue::FrontMatter(block) => {
                front = block.lines().find_map(|l| l.strip_prefix("title:")).map(|t| t.trim().trim_matches(['"', '\'']).to_owned());
            }
            NodeValue::Heading(h) => {
                blocks += 1;
                let text = text_of(node);
                if h.level == 1 && heading.is_none() && !text.trim().is_empty() {
                    heading = Some(text.clone());
                }
                first.get_or_insert(text);
            }
            NodeValue::Paragraph => {
                blocks += 1;
                if excerpts.len() < 2 {
                    let text = text_of(node);
                    if !text.trim().is_empty() {
                        first.get_or_insert_with(|| text.clone());
                        excerpts.push(text);
                    }
                }
            }
            NodeValue::TaskItem(_) => tasks += 1,
            NodeValue::Table(_) => {
                table += 1;
                blocks += 1;
            }
            NodeValue::MathBlock(_) => {
                math += 1;
                blocks += 1;
            }
            NodeValue::Math(m) if m.display_math => math += 1,
            NodeValue::CodeBlock(c) => {
                blocks += 1;
                if c.info.trim().eq_ignore_ascii_case("mermaid") { diagram += 1 } else { code += 1 }
            }
            NodeValue::Text(t) => {
                for (a, b) in find_tags(t, tag_can_start(node)) {
                    let tag = clean_tag(&t[a..b]);
                    if !f.tags.contains(&tag) {
                        f.tags.push(tag);
                    }
                }
            }
            NodeValue::WikiLink(w) => {
                let title = link_title(&w.url).to_owned();
                if !title.is_empty() && !f.links.contains(&title) {
                    f.links.push(title);
                }
            }
            NodeValue::Link(l) | NodeValue::Image(l) => {
                if let Some(id) = l.url.strip_prefix(FILE_SCHEME)
                    && !f.files.iter().any(|x| x == id)
                {
                    f.files.push(id.to_owned());
                }
            }
            _ => {}
        }
    }

    let title = front.filter(|t| !t.is_empty()).or(heading).or(first).unwrap_or_default();
    f.title = clip(&title, 120);
    f.excerpt = excerpts.iter().map(|e| clip(e, 160)).find(|e| *e != f.title).unwrap_or_default();
    f.kind = match () {
        () if tasks > 1 && tasks * 3 >= blocks => "checks",
        () if diagram > 0 && blocks < 12 => "diagram",
        () if math > 0 && blocks < 12 => "sigma",
        () if table > 0 && blocks < 12 => "table",
        () if code > 0 && blocks < 8 => "code",
        () => "notes",
    };
    f
}

/// Tags are stored in lowercase without the leading `#`.
pub fn clean_tag(tag: &str) -> String {
    tag.trim().trim_start_matches('#').split_whitespace().collect::<Vec<_>>().join("-").to_lowercase()
}

/// The byte range of a node that fits on one line.
fn range_of<'a>(node: &'a AstNode<'a>, starts: &[usize]) -> Option<std::ops::Range<usize>> {
    let p = node.data.borrow().sourcepos;
    let start = starts.get(p.start.line.checked_sub(1)?)? + p.start.column.saturating_sub(1);
    let end = starts.get(p.end.line.checked_sub(1)?)? + p.end.column;
    (start <= end).then_some(start..end)
}

fn line_starts(text: &str) -> Vec<usize> {
    std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect()
}

pub enum Reference<'a> {
    Wiki { target: &'a str, label: &'a str, embed: bool },
    Link { url: &'a str, label: &'a str, image: bool },
}

/// Replaces links and pictures with what `change` returns, outside code and formulas.
pub fn rewrite(text: &str, mut change: impl FnMut(Reference) -> Option<String>) -> String {
    let starts = line_starts(text);
    let arena = Arena::new();
    let root = parse_document(&arena, text, &options());
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for node in root.descendants() {
        let data = node.data.borrow();
        let Some(range) = range_of(node, &starts).filter(|r| r.start >= from) else { continue };
        let Some(source) = text.get(range.clone()) else { continue };
        let label = |open: usize| source.rfind("](").and_then(|end| source.get(open..end)).unwrap_or_default();
        let new = match &data.value {
            NodeValue::WikiLink(w) => change(Reference::Wiki { target: &w.url, label: &text_of(node), embed: w.embed }),
            NodeValue::Link(l) if source.starts_with('[') => change(Reference::Link { url: &l.url, label: label(1), image: false }),
            NodeValue::Image(l) if source.starts_with("![") => change(Reference::Link { url: &l.url, label: label(2), image: true }),
            _ => None,
        };
        if let Some(new) = new {
            out.push_str(&text[from..range.start]);
            out.push_str(&new);
            from = range.end;
        }
    }
    out.push_str(&text[from..]);
    out
}

fn front_matter(text: &str) -> Option<String> {
    let arena = Arena::new();
    let first = parse_document(&arena, text, &options()).first_child()?;
    match &first.data.borrow().value {
        NodeValue::FrontMatter(block) => Some(block.clone()),
        _ => None,
    }
}

/// Tags in the front matter, as `tags: [a, b]`, `tags: a, b` or a list with dashes.
pub fn front_matter_tags(text: &str) -> Vec<String> {
    let Some(block) = front_matter(text) else { return Vec::new() };
    let mut lines = block.lines().skip_while(|l| !l.starts_with("tags:"));
    let Some(first) = lines.next() else { return Vec::new() };
    let inline = first["tags:".len()..].trim().trim_start_matches('[').trim_end_matches(']').split(',').map(str::to_owned);
    let listed = lines.map_while(|l| l.trim_start().strip_prefix("- ").map(str::to_owned));
    inline.chain(listed).map(|t| clean_tag(t.trim().trim_matches(['"', '\'']))).filter(|t| !t.is_empty()).collect()
}

/// Gives a title to a text that has none.
pub fn titled(text: String, title: &str) -> String {
    let arena = Arena::new();
    let root = parse_document(&arena, &text, &options());
    let heading = root.children().any(|n| matches!(&n.data.borrow().value, NodeValue::Heading(h) if h.level == 1));
    if heading { text } else { with_title(&text, title) }
}

/// Adds a title above the text, after its front matter. A title already in the front matter stays the only one.
pub fn with_title(text: &str, title: &str) -> String {
    let front = front_matter(text).unwrap_or_default();
    if front.lines().any(|l| l.starts_with("title:")) {
        return text.to_owned();
    }
    let (front, body) = text.split_at(front.len().min(text.len()));
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    format!("{front}# {title}\n\n{}", body.trim_start_matches('\n'))
}

/// Renames a tag written in the text, outside code and formulas. With an empty `to` only the word remains.
pub(crate) fn rename_tag(text: &str, from: &str, to: &str) -> String {
    let starts = line_starts(text);
    let arena = Arena::new();
    let root = parse_document(&arena, text, &options());
    let mut found = Vec::new();
    for node in root.descendants() {
        let data = node.data.borrow();
        if !matches!(data.value, NodeValue::Text(_)) {
            continue;
        }
        let Some(range) = range_of(node, &starts) else { continue };
        let Some(source) = text.get(range.clone()) else { continue };
        for (a, b) in find_tags(source, tag_can_start(node)) {
            if clean_tag(&source[a..b]) == from {
                found.push((range.start + a, range.start + b));
            }
        }
    }
    let mut out = text.to_owned();
    for (a, b) in found.into_iter().rev() {
        let new = if to.is_empty() { out[a + 1..b].to_owned() } else { format!("#{to}") };
        out.replace_range(a..b, &new);
    }
    out
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Heading {
    pub level: u8,
    pub text: String,
    /// Zero-based line in the source.
    pub line: usize,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Task {
    pub line: usize,
    pub text: String,
    pub done: bool,
    /// Index of the heading the task belongs to.
    pub heading: Option<usize>,
}

#[derive(Debug, Default, Serialize, TS)]
#[ts(export)]
pub struct Outline {
    pub headings: Vec<Heading>,
    pub tasks: Vec<Task>,
    pub words: usize,
    pub chars: usize,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Rendered {
    pub html: String,
    pub outline: Outline,
}

pub fn outline(text: &str) -> Outline {
    let arena = Arena::new();
    outline_of(parse_document(&arena, text, &options()), text)
}

pub(crate) fn outline_of<'a>(root: &'a AstNode<'a>, text: &str) -> Outline {
    let mut out = Outline { chars: text.chars().count(), ..Default::default() };
    for node in root.descendants() {
        let data = node.data.borrow();
        let line = data.sourcepos.start.line.saturating_sub(1);
        match &data.value {
            NodeValue::Heading(h) => out.headings.push(Heading { level: h.level, text: clip(&text_of(node), 200), line }),
            NodeValue::TaskItem(t) => {
                let own = node.children().find(|c| matches!(c.data.borrow().value, NodeValue::Paragraph));
                out.tasks.push(Task {
                    line,
                    text: own.map(|p| clip(&text_of(p), 300)).unwrap_or_default(),
                    done: t.symbol.is_some(),
                    heading: out.headings.len().checked_sub(1),
                });
            }
            NodeValue::Text(t) => {
                out.words += t.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count();
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_title_comes_from_front_matter_then_heading_then_text() {
        assert_eq!(facts("---\ntitle: \"Dal file\"\n---\n# Altro").title, "Dal file");
        assert_eq!(facts("testo\n\n# Titolo **vero**").title, "Titolo vero");
        assert_eq!(facts("## Solo secondo livello").title, "Solo secondo livello");
        assert_eq!(facts("Una riga\ndi testo").title, "Una riga di testo");
        assert_eq!(facts("").title, "");
        assert_eq!(facts("# ").title, "");
    }

    #[test]
    fn the_excerpt_skips_the_title_and_the_markup() {
        let f = facts("# Viaggio\n\n- [ ] Prenotare il **treno**\n- [ ] Altro");
        assert_eq!(f.excerpt, "Prenotare il treno");
        assert_eq!(f.kind, "checks");
        assert_eq!(facts("Solo testo").excerpt, "");
    }

    #[test]
    fn tags_links_and_files_ignore_code() {
        let f = facts(
            "#Casa e (#due/tre) ma non a#b, #1, C# o `#codice`\n\n```\n#no [[No]]\n```\n[[Nota#Parte|etichetta]] ![x](attachment:abc)",
        );
        assert_eq!(f.tags, ["casa", "due/tre"]);
        assert_eq!(f.links, ["Nota"]);
        assert_eq!(f.files, ["abc"]);
    }

    #[test]
    fn renaming_a_tag_leaves_code_alone() {
        let text = "#Casa è #casa, non #casale\n\n- voce **#casa** `#casa`\n> à #casa\n\n```\n#casa\n```";
        assert_eq!(
            rename_tag(text, "casa", "nido"),
            "#nido è #nido, non #casale\n\n- voce **#nido** `#casa`\n> à #nido\n\n```\n#casa\n```"
        );
        assert_eq!(rename_tag("a #casa", "casa", ""), "a casa");
    }

    #[test]
    fn kinds_follow_the_content() {
        assert_eq!(facts("# A\n\n$$\nx\n$$").kind, "sigma");
        assert_eq!(facts("# A\n\n| a | b |\n| --- | --- |\n| 1 | 2 |").kind, "table");
        assert_eq!(facts("```mermaid\npie\n```").kind, "diagram");
        assert_eq!(facts("# A\n\ntesto").kind, "notes");
    }

    #[test]
    fn the_outline_keeps_source_lines() {
        let o = outline("---\ntitle: x\n---\n\n# Uno\n\n- [x] fatto\n- [ ] da fare\n\n## Due\n\n> - [ ] citata");
        assert_eq!(o.headings.iter().map(|h| (h.level, h.line)).collect::<Vec<_>>(), [(1, 4), (2, 9)]);
        assert_eq!(
            o.tasks.iter().map(|t| (t.line, t.done, t.heading)).collect::<Vec<_>>(),
            [(6, true, Some(0)), (7, false, Some(0)), (11, false, Some(1))]
        );
        assert_eq!(o.tasks[1].text, "da fare");
    }
}
