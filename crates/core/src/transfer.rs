//! Notes that come from files and go to files.

use std::{
    collections::{HashMap, HashSet},
    io::{Cursor, Read, Write},
    path::Path,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Serialize;
use ts_rs::TS;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{
    Error, Result,
    markdown::{self, FILE_SCHEME, Lang, Reference, RenderOptions, escaped, theme::Theme, title_key},
    store::{Import, ImportFile, OpenNote, State, Store, clean_name, now},
};

#[derive(Debug, Default, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ImportReport {
    pub added: usize,
    /// Already in the archive with the same text.
    pub known: usize,
    /// Files or notes that could not be read.
    pub failed: Vec<String>,
}

// Import

/// The text of a file, whatever common encoding it uses.
pub fn decode(bytes: &[u8]) -> String {
    let (text, _, broken) = encoding_rs::UTF_8.decode(bytes);
    let text = if broken { encoding_rs::WINDOWS_1252.decode(bytes).0 } else { text };
    text.replace("\r\n", "\n").replace('\r', "\n").replace('\0', "")
}

fn is_markdown(path: &str) -> bool {
    let path = path.to_lowercase();
    [".md", ".markdown", ".mdown", ".mkd", ".txt"].iter().any(|e| path.ends_with(e))
}

fn stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

/// `target` seen from the folder of `from`, without `.` and `..`.
fn resolve(from: &str, target: &str) -> String {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in target.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

type Reader<'a> = Box<dyn Fn(&str) -> Result<Vec<u8>> + 'a>;

/// Files that can be imported together, by path with `/` separators.
pub struct Tree<'a> {
    pub paths: Vec<String>,
    pub read: Reader<'a>,
}

impl<'a> Tree<'a> {
    pub fn files(files: Vec<(String, Vec<u8>)>) -> Tree<'static> {
        let files: HashMap<String, Vec<u8>> = files.into_iter().map(|(n, d)| (n.replace('\\', "/"), d)).collect();
        let mut paths: Vec<String> = files.keys().cloned().collect();
        paths.sort();
        Tree { paths, read: Box::new(move |p| files.get(p).cloned().ok_or(Error::NotFound)) }
    }

    pub fn zip(bytes: Vec<u8>) -> Result<Tree<'static>> {
        let archive = ZipArchive::new(Cursor::new(bytes)).map_err(|_| Error::Damaged)?;
        let paths = archive
            .file_names()
            .filter_map(std::result::Result::ok)
            .filter(|n| !n.ends_with('/'))
            .map(std::borrow::Cow::into_owned)
            .collect();
        let archive = std::cell::RefCell::new(archive);
        let read = move |path: &str| {
            let mut archive = archive.borrow_mut();
            let file = archive.by_name(path).map_err(|_| Error::Damaged)?;
            read_limited(file)
        };
        Ok(Tree { paths, read: Box::new(read) })
    }

    pub fn folder(root: &'a Path) -> Result<Tree<'a>> {
        let mut paths = Vec::new();
        let mut open = vec![root.to_owned()];
        while let Some(dir) = open.pop() {
            for entry in std::fs::read_dir(&dir)? {
                let entry = entry?;
                let kind = entry.file_type()?;
                if entry.file_name().to_string_lossy().starts_with('.') {
                    continue;
                }
                if kind.is_dir() && entry.file_name() != "node_modules" {
                    open.push(entry.path());
                } else if kind.is_file()
                    && let Ok(path) = entry.path().strip_prefix(root)
                {
                    paths.push(path.to_string_lossy().replace('\\', "/"));
                }
            }
        }
        paths.sort();
        let read = move |path: &str| read_limited(std::fs::File::open(root.join(path))?);
        Ok(Tree { paths, read: Box::new(read) })
    }
}

/// A compressed file can be much larger than it looks: reading stops at the size of the largest attachment.
fn read_limited(file: impl Read) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    file.take(crate::store::MAX_FILE as u64 + 1).read_to_end(&mut data)?;
    if data.len() > crate::store::MAX_FILE { Err(Error::TooLarge) } else { Ok(data) }
}

/// Imports the Markdown files of a tree. First-level folders become categories; links between the files and the
/// pictures they show keep working.
pub fn import_tree(store: &mut Store, tree: &Tree) -> Result<ImportReport> {
    let mut report = ImportReport::default();
    let mut texts = Vec::new();
    for path in tree.paths.iter().filter(|p| is_markdown(p)) {
        match (tree.read)(path) {
            Ok(data) if data.len() <= crate::store::MAX_TEXT => texts.push((path.clone(), markdown::titled(decode(&data), stem(path)))),
            _ => report.failed.push(path.clone()),
        }
    }
    let common = common_folder(&texts.iter().map(|t| t.0.as_str()).collect::<Vec<_>>());
    let titles: HashMap<&str, String> = texts.iter().map(|(p, t)| (p.as_str(), markdown::facts(t).title)).collect();
    let by_stem: HashMap<String, &String> = titles.iter().map(|(p, t)| (title_key(stem(p)), t)).collect();
    let by_name: HashMap<String, &String> = tree.paths.iter().map(|p| (p.rsplit('/').next().unwrap_or(p).to_lowercase(), p)).collect();

    let imports = texts.iter().map(|(path, text)| {
        let mut files: Vec<ImportFile> = Vec::new();
        let mut attach = |target: &str| -> Option<String> {
            let target = percent_encoding::percent_decode_str(target).decode_utf8_lossy().into_owned();
            let full = resolve(path, &target);
            let name = target.rsplit(['/', '\\']).next().unwrap_or_default().to_lowercase();
            let found = tree.paths.iter().find(|p| **p == full).or_else(|| by_name.get(&name).copied())?;
            if !files.iter().any(|f| f.key == *found) {
                files.push(ImportFile {
                    key: found.clone(),
                    name: found.rsplit('/').next().unwrap_or(found).to_owned(),
                    data: (tree.read)(found).ok()?,
                });
            }
            files.iter().position(|f| f.key == *found).map(|i| format!("{FILE_SCHEME}import-{i}-"))
        };
        let text = markdown::rewrite(text, |r| match r {
            Reference::Wiki { target, label, embed } => {
                let (note, heading) = target.split_once('#').map_or((target, None), |(n, h)| (n, Some(h)));
                if let Some(title) = by_stem.get(&title_key(stem_of_link(note))) {
                    if title_key(title) == title_key(note) {
                        return None;
                    }
                    let heading = heading.map_or(String::new(), |h| format!("#{h}"));
                    let shown = if label == target { note } else { label };
                    return Some(if embed { format!("![[{title}{heading}]]") } else { format!("[[{title}{heading}|{shown}]]") });
                }
                let picture =
                    [".png", ".jpg", ".jpeg", ".gif", ".webp", ".avif", ".bmp", ".pdf"].iter().any(|e| note.to_lowercase().ends_with(e));
                if !picture {
                    return None;
                }
                let url = attach(note)?;
                Some(format!("{}[{}]({url})", if embed { "!" } else { "" }, stem(note)))
            }
            Reference::Link { url, label, image } => {
                if url.contains("://")
                    || url.starts_with("mailto:")
                    || url.starts_with('#')
                    || url.starts_with(FILE_SCHEME)
                    || url.is_empty()
                {
                    return None;
                }
                let (file, heading) = url.split_once('#').map_or((url, None), |(f, h)| (f, Some(h)));
                let full = resolve(path, &percent_encoding::percent_decode_str(file).decode_utf8_lossy());
                if let Some(title) = titles.get(full.as_str()).filter(|_| !image) {
                    let heading = heading.map_or(String::new(), |h| format!("#{h}"));
                    return Some(if label == title { format!("[[{title}{heading}]]") } else { format!("[[{title}{heading}|{label}]]") });
                }
                Some(format!("{}[{label}]({})", if image { "!" } else { "" }, attach(url)?))
            }
        });
        for (i, f) in files.iter_mut().enumerate() {
            f.key = format!("import-{i}-");
        }
        let inside = path.strip_prefix(&common).unwrap_or(path);
        let at = now();
        Import {
            category: inside.split_once('/').map(|(folder, _)| folder.to_owned()).unwrap_or_default(),
            tags: markdown::front_matter_tags(&text),
            text,
            files,
            created: at,
            updated: at,
            ..Default::default()
        }
    });
    let (added, known) = store.import(imports)?;
    Ok(ImportReport { added, known, ..report })
}

/// `folder/note.md` and `note` name the same note.
fn stem_of_link(target: &str) -> &str {
    let name = target.rsplit('/').next().unwrap_or(target);
    if is_markdown(name) { stem(name) } else { name }
}

/// The folder that holds every path, with its final `/`.
fn common_folder(paths: &[&str]) -> String {
    let Some(first) = paths.first() else { return String::new() };
    let mut common = first.rsplit_once('/').map_or("", |(dir, _)| dir).to_owned();
    while !common.is_empty() && !paths.iter().all(|p| p.starts_with(&format!("{common}/"))) {
        common = common.rsplit_once('/').map_or("", |(dir, _)| dir).to_owned();
    }
    if common.is_empty() { common } else { format!("{common}/") }
}

// Export

/// A file ready to be saved.
pub struct Export {
    pub name: String,
    pub data: Vec<u8>,
}

fn file_name(title: &str) -> String {
    if title.trim().is_empty() { "Nota".into() } else { clean_name(title).chars().take(80).collect::<String>().trim().to_owned() }
}

/// One note becomes a `.md` file, or a ZIP when it has attachments. More notes become a ZIP with a folder for
/// each category.
pub fn export_markdown(store: &Store, ids: &[String]) -> Result<Export> {
    let notes: Vec<OpenNote> = ids.iter().map(|id| store.read(id)).collect::<Result<_>>()?;
    if let [only] = &notes[..]
        && markdown::facts(&only.text).files.is_empty()
    {
        return Ok(Export { name: format!("{}.md", file_name(&only.note.title)), data: only.text.clone().into_bytes() });
    }
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let damaged = |e: zip::result::ZipError| Error::Invalid(e.to_string());
    let mut used = HashSet::new();
    let mut unique = |path: String| {
        let (base, extension) = path.rsplit_once('.').map_or((path.as_str(), ""), |(b, e)| (b, e));
        let names = std::iter::once(path.clone()).chain((2..).map(|i| format!("{base} ({i}).{extension}")));
        names.into_iter().find(|n| used.insert(n.to_lowercase())).unwrap_or_default()
    };
    for OpenNote { note, text } in &notes {
        let folder = match (note.state, note.category.trim()) {
            (State::Trash, _) => "Cestino/".to_owned(),
            (_, "") => String::new(),
            (_, category) => format!("{}/", clean_name(category)),
        };
        let mut text = text.clone();
        for id in markdown::facts(&text).files {
            let Ok((info, data)) = store.file(&id) else { continue };
            let path = unique(format!("{folder}allegati/{}", clean_name(&info.name)));
            zip.start_file(&path, SimpleFileOptions::default()).map_err(damaged)?;
            zip.write_all(&data)?;
            let relative = path.strip_prefix(&folder).unwrap_or(&path).replace(' ', "%20").replace('(', "%28").replace(')', "%29");
            text = text.replace(&format!("{FILE_SCHEME}{id}"), &relative);
        }
        zip.start_file(unique(format!("{folder}{}.md", file_name(&note.title))), SimpleFileOptions::default()).map_err(damaged)?;
        zip.write_all(text.as_bytes())?;
    }
    let data = zip.finish().map_err(damaged)?.into_inner();
    let name = if let [only] = &notes[..] { file_name(&only.note.title) } else { "Markdown MkII".into() };
    Ok(Export { name: format!("{name}.zip"), data })
}

pub struct HtmlOptions {
    pub theme: Theme,
    pub lang: Lang,
    pub toc: bool,
    pub remote_images: bool,
}

const DOC_CSS: &str = include_str!("../assets/doc.css");

/// A single page that opens in any browser, with pictures inside it and no scripts.
pub fn export_html(store: &Store, id: &str, options: &HtmlOptions) -> Result<Export> {
    let OpenNote { note, text } = store.read(id)?;
    let picture = |id: &str| {
        let (info, data) = store.file(id).ok()?;
        info.mime.starts_with("image/").then(|| format!("data:{};base64,{}", info.mime, STANDARD.encode(data)))
    };
    let render = RenderOptions {
        theme: options.theme,
        lang: options.lang,
        remote_images: options.remote_images,
        file: &picture,
        exists: &|_| true,
        embed: &|key| {
            store.find_title(key).ok().flatten().and_then(|id| store.read(&id).ok()).filter(|n| !n.note.protected).map(|n| n.text)
        },
        interactive: false,
    };
    let (body, outline) = markdown::render(&text, &render);
    let body = anchored(&body);
    let mut toc = String::new();
    if options.toc && outline.headings.len() > 2 {
        let title = if options.lang == Lang::It { "Indice" } else { "Contents" };
        toc = format!("<nav class=\"md-toc\"><strong>{title}</strong>");
        for h in outline.headings.iter().filter(|h| h.level <= 3) {
            toc.push_str(&format!("<a class=\"l{}\" href=\"#{}\">{}</a>", h.level, escaped(&markdown::slug(&h.text)), escaped(&h.text)));
        }
        toc.push_str("</nav>");
    }
    let p = options.theme.palette();
    let html = format!(
        "<!DOCTYPE html>\n<html lang=\"{}\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n\
         <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; img-src data: http: https:\">\n\
         <title>{}</title>\n<style>\n:root{{color-scheme:{};--acc:{};--bg:{};--gr:{};--ink:{};--ink2:{};--wash:{};--wash2:{};--line:{};--fill:{};--fill2:{}}}\n\
         body{{margin:0;background:var(--bg);color:var(--ink);font-family:Figtree,\"Segoe UI\",Roboto,system-ui,sans-serif}}\n{DOC_CSS}</style>\n</head>\n\
         <body{}>\n<article class=\"doc\" style=\"padding-block:48px\">\n{toc}{body}\n</article>\n</body>\n</html>\n",
        if options.lang == Lang::It { "it" } else { "en" },
        escaped(&note.title),
        if options.theme.dark { "dark" } else { "light" },
        p.accent,
        p.paper,
        p.ground,
        p.ink,
        p.soft,
        p.wash,
        p.wash,
        p.line,
        p.ground,
        p.line,
        if options.theme.dark { " class=\"dark\"" } else { "" },
    );
    Ok(Export { name: format!("{}.html", file_name(&note.title)), data: html.into_bytes() })
}

/// Turns the links the app follows by itself into plain links inside the page.
fn anchored(html: &str) -> String {
    html.replace(" data-h=\"", " id=\"")
        .replace("<a class=\"md-wl\" data-to=\"", "<a class=\"md-wl\" href=\"#")
        .replace(" data-fn=\"", " href=\"#fn-")
        .replace(" data-fd=\"", " id=\"fn-")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{markdown::theme::Accent, store::NewNote};

    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0];

    fn open() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("notes.mkii")).unwrap();
        (dir, store)
    }

    fn text_by_title(store: &Store, title: &str) -> String {
        store.read(&store.find_title(title).unwrap().unwrap_or_else(|| panic!("{title}"))).unwrap().text
    }

    #[test]
    fn encodings_are_recognised() {
        assert_eq!(decode("\u{feff}perché\r\nsì".as_bytes()), "perché\nsì");
        assert_eq!(decode(&[0xFF, 0xFE, b'a', 0, 0xE8, 0]), "aè");
        assert_eq!(decode(&[b'p', 0xE8, 0x80]), "pè€");
    }

    #[test]
    fn a_vault_keeps_folders_links_and_pictures() {
        let (_dir, mut store) = open();
        let tree = Tree::files(vec![
            ("Vault/Viaggi/lisbona.md".into(), b"# Viaggio a Lisbona\n\nVedi [budget](../Casa/Spese.md), [[Spese#Totale|qui]] e ![[foto mare.png]]\n\n![x](img/foto%20mare.png) ![y](manca.png) [web](https://example.com)".to_vec()),
            ("Vault/Viaggi/img/foto mare.png".into(), PNG.to_vec()),
            ("Vault/Casa/Spese.md".into(), "---\ntags: [conti, \"Casa Nuova\"]\n---\nsolo testo, vedi [[lisbona]]".into()),
            ("Vault/appunti.txt".into(), b"testo semplice".to_vec()),
        ]);
        let report = import_tree(&mut store, &tree).unwrap();
        assert_eq!(report, ImportReport { added: 3, known: 0, failed: vec![] });
        let trip = text_by_title(&store, "Viaggio a Lisbona");
        assert!(trip.contains("Vedi [[Spese|budget]], [[Spese#Totale|qui]] e ![foto mare](attachment:"), "{trip}");
        assert!(trip.contains("![y](manca.png) [web](https://example.com)"), "{trip}");
        let files = markdown::facts(&trip).files;
        assert_eq!(files.len(), 1, "the same picture is stored once");
        assert_eq!(store.file(&files[0]).unwrap().1, PNG);
        let spese = text_by_title(&store, "Spese");
        assert!(spese.contains("# Spese") && spese.contains("[[Viaggio a Lisbona|lisbona]]"), "{spese}");
        let notes = store.catalog().unwrap();
        let note = |t: &str| notes.iter().find(|n| n.title == t).unwrap();
        assert_eq!(note("Viaggio a Lisbona").category, "Viaggi");
        assert_eq!(note("Spese").tags, ["casa-nuova", "conti"]);
        assert_eq!(note("appunti").category, "");
        assert_eq!(import_tree(&mut store, &Tree::files(vec![("appunti.txt".into(), b"testo semplice".to_vec())])).unwrap().known, 1);
    }

    #[test]
    fn exporting_and_importing_again_gives_the_same_notes() {
        let (_dir, mut store) = open();
        let a = store
            .create(&NewNote { text: "# A: prova\n\nvedi [[B]]".into(), category: Some("Uno/Due".into()), ..Default::default() })
            .unwrap();
        let link = store.attach(&a.id, "foto (1).png", PNG).unwrap();
        let a = store.save(&a.id, a.rev, &format!("# A: prova\n\nvedi [[B]]\n\n{link}")).unwrap();
        let b = store.create(&NewNote { text: "# B\n\ntesto".into(), ..Default::default() }).unwrap();

        assert_eq!(export_markdown(&store, std::slice::from_ref(&b.id)).unwrap().name, "B.md");
        assert_eq!(export_markdown(&store, std::slice::from_ref(&a.id)).unwrap().name, "A- prova.zip");
        let zip = export_markdown(&store, &[a.id, b.id]).unwrap();
        let (_other, mut other) = open();
        let report = import_tree(&mut other, &Tree::zip(zip.data).unwrap()).unwrap();
        assert_eq!((report.added, report.failed.len()), (2, 0));
        let text = text_by_title(&other, "A: prova");
        assert!(
            text.starts_with("# A: prova\n\nvedi [[B]]\n\n![foto -1-.png](attachment:")
                || text.starts_with("# A: prova\n\nvedi [[B]]\n\n![foto (1).png](attachment:"),
            "{text}"
        );
        assert_eq!(other.file(&markdown::facts(&text).files[0]).unwrap().1, PNG);
    }

    #[test]
    fn a_page_is_complete_and_has_no_scripts() {
        let (_dir, mut store) = open();
        let n = store
            .create(&NewNote {
                text: "# Titolo \\<x>\n\n## Uno\n\n## Due\n\ntesto[^1] [su](#uno) $x$\n\n[^1]: nota\n\n<script>alert(1)</script>".into(),
                ..Default::default()
            })
            .unwrap();
        let options = HtmlOptions { theme: Theme { accent: Accent::Blu, dark: true }, lang: Lang::It, toc: true, remote_images: false };
        let page = export_html(&store, &n.id, &options).unwrap();
        let html = String::from_utf8(page.data).unwrap();
        assert_eq!(page.name, "Titolo -x-.html");
        for part in ["<title>Titolo &lt;x&gt;</title>", "id=\"uno\"", "href=\"#uno\"", "id=\"fn-1\"", "href=\"#fn-1\"", "md-toc", "<svg"] {
            assert!(html.contains(part), "{part}");
        }
        assert!(!html.contains("<script") && !html.contains("data-h="));
    }
}
