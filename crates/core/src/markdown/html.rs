//! From the syntax tree to HTML, for the preview and for exported pages.
//!
//! Notes may hold HTML written by anyone, so the whole document goes through a sanitizer. The parts the app
//! draws itself (formulas, diagrams, pictures, checkboxes) are added after it, in place of numbered markers.

use std::{borrow::Cow, collections::HashSet, sync::LazyLock};

use ammonia::{Builder, UrlRelative};
use comrak::{
    Arena,
    nodes::{AstNode, CalloutFold, ListType, NodeCallout, NodeTable, NodeValue, TableAlignment},
    parse_document,
};
use serde::Deserialize;
use ts_rs::TS;

use super::{
    FILE_SCHEME, Outline, clean_tag, code, figures, find_tags, link_title, options, outline_of, slug, tag_can_start, text_of, theme::Theme,
    title_key,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Lang {
    It,
    En,
}

pub struct RenderOptions<'a> {
    pub theme: Theme,
    pub lang: Lang,
    /// A picture on the web reveals when a note is read, so it loads only if the user allows it.
    pub remote_images: bool,
    /// Address of an attachment, or `None` when it is not available.
    pub file: &'a dyn Fn(&str) -> Option<String>,
    /// Whether a note with this title key exists.
    pub exists: &'a dyn Fn(&str) -> bool,
    /// Text of a note embedded with `![[Title]]`, by title key.
    pub embed: &'a dyn Fn(&str) -> Option<String>,
    /// Checkboxes can be ticked and code can be copied.
    pub interactive: bool,
}

pub fn escape(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
}

pub fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    escape(text, &mut out);
    out
}

/// Addresses that may be opened outside the app.
pub fn safe_url(url: &str) -> bool {
    let url = url.trim_start().to_ascii_lowercase();
    ["https://", "http://", "mailto:"].iter().any(|s| url.starts_with(s))
}

const CLASSES: &[&str] = &[
    "md-q", "md-co", "md-ct", "md-tip", "md-warn", "md-bad", "md-task", "md-done", "md-tw", "md-r", "md-c", "md-cd", "md-cl", "md-err",
    "md-fn", "md-fns", "md-wl", "md-miss", "md-file", "md-noimg", "md-tag", "md-embed", "md-x", "t-m", "t-s", "t-n", "t-k", "t-f",
];

const TAGS: &[&str] = &[
    "a",
    "abbr",
    "b",
    "blockquote",
    "br",
    "caption",
    "code",
    "dd",
    "del",
    "details",
    "div",
    "dl",
    "dt",
    "em",
    "figcaption",
    "figure",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "hr",
    "i",
    "ins",
    "kbd",
    "li",
    "mark",
    "ol",
    "p",
    "pre",
    "q",
    "s",
    "samp",
    "section",
    "small",
    "span",
    "strong",
    "sub",
    "summary",
    "sup",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "tr",
    "u",
    "ul",
    "var",
];

/// `img` is missing on purpose: every picture goes through `Writer::image`, so HTML in a note cannot load one.
static SANITIZER: LazyLock<Builder<'static>> = LazyLock::new(|| {
    let mut b = Builder::empty();
    b.tags(TAGS.iter().copied().collect())
        .clean_content_tags(HashSet::from([
            "script", "style", "iframe", "object", "svg", "math", "template", "noscript", "title", "textarea", "select",
        ]))
        .generic_attributes(HashSet::from(["title", "data-l", "data-h", "data-x"]))
        .url_schemes(HashSet::from(["http", "https", "mailto"]))
        .url_relative(UrlRelative::Deny)
        .link_rel(Some("noopener noreferrer"));
    for tag in TAGS {
        b.add_allowed_classes(*tag, CLASSES);
    }
    b.add_tag_attributes("a", ["href", "data-note", "data-to", "data-file", "data-fn"])
        .add_tag_attributes("span", ["data-tag"])
        .add_tag_attributes("li", ["data-fd"])
        .add_tag_attributes("ol", ["start"])
        .add_tag_attributes("details", ["open"])
        .add_tag_attributes("td", ["colspan", "rowspan"])
        .add_tag_attributes("th", ["colspan", "rowspan"]);
    b
});

const MAX_DEPTH: usize = 100;

pub fn render(text: &str, opts: &RenderOptions) -> (String, Outline) {
    let arena = Arena::new();
    let root = parse_document(&arena, text, &options());
    let mut w = Writer { out: String::with_capacity(text.len() * 2), parts: Vec::new(), opts, embedded: false, footnotes: Vec::new() };
    w.children(root, 0);
    w.footnotes();
    let clean = SANITIZER.clean(&w.out).to_string();
    (fill(&clean, &w.parts), outline_of(root, text))
}

/// Puts the trusted parts in place of their markers.
fn fill(html: &str, parts: &[String]) -> String {
    const OPEN: &str = "<i class=\"md-x\" data-x=\"";
    let mut out = String::with_capacity(html.len() + parts.iter().map(String::len).sum::<usize>());
    let mut rest = html;
    while let Some(at) = rest.find(OPEN) {
        out.push_str(&rest[..at]);
        rest = &rest[at + OPEN.len()..];
        let Some((number, after)) = rest.split_once("\"></i>") else { break };
        if let Some(part) = number.parse().ok().and_then(|n: usize| parts.get(n)) {
            out.push_str(part);
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

struct Writer<'o> {
    out: String,
    /// Trusted HTML that replaces `<i class="md-x" data-x="n"></i>`.
    parts: Vec<String>,
    opts: &'o RenderOptions<'o>,
    embedded: bool,
    footnotes: Vec<(String, String)>,
}

impl Writer<'_> {
    fn part(&mut self, html: String) {
        self.out.push_str(&format!("<i class=\"md-x\" data-x=\"{}\"></i>", self.parts.len()));
        self.parts.push(html);
    }

    fn word(&self, it: &'static str, en: &'static str) -> &'static str {
        if self.opts.lang == Lang::It { it } else { en }
    }

    fn children<'a>(&mut self, node: &'a AstNode<'a>, depth: usize) {
        for child in node.children() {
            self.node(child, depth + 1);
        }
    }

    fn wrap<'a>(&mut self, node: &'a AstNode<'a>, depth: usize, open: &str, close: &str) {
        self.out.push_str(open);
        self.children(node, depth);
        self.out.push_str(close);
    }

    fn node<'a>(&mut self, node: &'a AstNode<'a>, depth: usize) {
        if depth > MAX_DEPTH {
            return escape(&text_of(node), &mut self.out);
        }
        let data = node.data.borrow();
        let source_line = data.sourcepos.start.line.saturating_sub(1);
        let line = if self.embedded { String::new() } else { format!(" data-l=\"{source_line}\"") };
        match &data.value {
            NodeValue::FrontMatter(_) => {}
            NodeValue::Heading(h) => {
                let open = format!("<h{}{line} data-h=\"{}\">", h.level, escaped(&slug(&text_of(node))));
                self.wrap(node, depth, &open, &format!("</h{}>", h.level));
            }
            NodeValue::Paragraph => {
                let list = node.parent().and_then(|item| item.parent());
                if list.is_some_and(|l| matches!(&l.data.borrow().value, NodeValue::List(l) if l.tight)) {
                    self.children(node, depth);
                } else {
                    self.wrap(node, depth, &format!("<p{line}>"), "</p>");
                }
            }
            NodeValue::BlockQuote => self.wrap(node, depth, &format!("<blockquote class=\"md-q\"{line}>"), "</blockquote>"),
            NodeValue::Callout(c) => self.callout(node, c, &line, depth),
            NodeValue::List(l) if l.list_type == ListType::Ordered => {
                let start = if l.start == 1 { String::new() } else { format!(" start=\"{}\"", l.start) };
                self.wrap(node, depth, &format!("<ol{line}{start}>"), "</ol>");
            }
            NodeValue::List(_) => self.wrap(node, depth, &format!("<ul{line}>"), "</ul>"),
            NodeValue::Item(_) => self.wrap(node, depth, &format!("<li{line}>"), "</li>"),
            NodeValue::TaskItem(t) => {
                let done = t.symbol.is_some();
                let name = node.first_child().map(text_of).unwrap_or_default();
                self.out.push_str(&format!("<li class=\"md-task{}\"{line}>", if done { " md-done" } else { "" }));
                let live = self.opts.interactive && !self.embedded;
                self.part(format!(
                    "<input class=\"ck\" type=\"checkbox\" aria-label=\"{}\"{}{}>",
                    escaped(name.trim()),
                    if live { format!(" data-t=\"{source_line}\"") } else { " disabled".into() },
                    if done { " checked" } else { "" }
                ));
                self.wrap(node, depth, "<div>", "</div></li>");
            }
            NodeValue::CodeBlock(c) => self.code_block(&c.info, &c.literal, &line),
            NodeValue::MathBlock(m) => self.formula(&m.literal, &line),
            NodeValue::HtmlBlock(h) => self.out.push_str(&h.literal),
            NodeValue::HtmlInline(h) => self.out.push_str(h),
            NodeValue::ThematicBreak(_) => self.out.push_str(&format!("<hr{line}>")),
            NodeValue::Table(t) => self.table(node, t, &line, depth),
            NodeValue::FootnoteDefinition(f) => {
                let start = self.out.len();
                self.children(node, depth);
                let body = self.out.split_off(start);
                self.footnotes.push((f.name.clone(), body));
            }
            NodeValue::FootnoteReference(f) => {
                self.out.push_str(&format!("<sup class=\"md-fn\"><a data-fn=\"{}\">{}</a></sup>", escaped(&f.name), f.ref_num));
            }
            NodeValue::Text(t) => self.text(t, tag_can_start(node)),
            NodeValue::SoftBreak => self.out.push('\n'),
            NodeValue::LineBreak => self.out.push_str("<br>"),
            NodeValue::Code(c) => {
                self.out.push_str("<code>");
                escape(&c.literal, &mut self.out);
                self.out.push_str("</code>");
            }
            NodeValue::Emph(_) => self.wrap(node, depth, "<em>", "</em>"),
            NodeValue::Strong(_) => self.wrap(node, depth, "<strong>", "</strong>"),
            NodeValue::Strikethrough(_) => self.wrap(node, depth, "<del>", "</del>"),
            NodeValue::Highlight => self.wrap(node, depth, "<mark>", "</mark>"),
            NodeValue::Math(m) => match figures::math(&m.literal, m.display_math) {
                Ok(svg) => {
                    let class = if m.display_math { "md-fx" } else { "md-m" };
                    self.part(format!("<span class=\"{class}\" role=\"img\" aria-label=\"{}\">{svg}</span>", escaped(m.literal.trim())));
                }
                Err(reason) => {
                    let html = format!("<code class=\"md-err\" title=\"{}\">{}</code>", escaped(&reason), escaped(&m.literal));
                    self.out.push_str(&html);
                }
            },
            NodeValue::Link(l) => {
                let open = if let Some(id) = l.url.strip_prefix(FILE_SCHEME) {
                    format!("<a class=\"md-file\" data-file=\"{}\">", escaped(id))
                } else if safe_url(&l.url) {
                    format!("<a href=\"{}\">", escaped(&l.url))
                } else if let Some(heading) = l.url.strip_prefix('#') {
                    let heading = percent_encoding::percent_decode_str(heading).decode_utf8_lossy();
                    format!("<a class=\"md-wl\" data-to=\"{}\">", escaped(&slug(&heading)))
                } else {
                    format!("<a title=\"{}\">", escaped(&l.url))
                };
                self.wrap(node, depth, &open, "</a>");
            }
            NodeValue::Image(l) => self.image(&l.url, &text_of(node)),
            NodeValue::WikiLink(w) => {
                let title = link_title(&w.url).to_owned();
                if w.embed
                    && !self.embedded
                    && let Some(text) = (self.opts.embed)(&title_key(&title))
                {
                    return self.embed(&title, &text);
                }
                let found = title.is_empty() || (self.opts.exists)(&title_key(&title));
                let to = w.url.split_once('#').map_or(String::new(), |(_, h)| format!(" data-to=\"{}\"", escaped(&slug(h))));
                let open = format!("<a class=\"md-wl{}\" data-note=\"{}\"{to}>", if found { "" } else { " md-miss" }, escaped(&title));
                self.wrap(node, depth, &open, "</a>");
            }
            _ => self.children(node, depth),
        }
    }

    fn callout<'a>(&mut self, node: &'a AstNode<'a>, c: &NodeCallout, line: &str, depth: usize) {
        let tone = match c.callout_type.to_ascii_lowercase().as_str() {
            "tip" | "hint" | "success" | "check" | "done" => " md-tip",
            "warning" | "attention" | "caution" | "important" | "question" | "help" | "faq" => " md-warn",
            "danger" | "error" | "bug" | "failure" | "fail" | "missing" => " md-bad",
            _ => "",
        };
        let (tag, label, open) = match c.fold {
            CalloutFold::Expanded => ("details", "summary", " open=\"\""),
            CalloutFold::Collapsed => ("details", "summary", ""),
            _ => ("div", "strong", ""),
        };
        let mut body = node.children().peekable();
        let title = body.next_if(|n| matches!(n.data.borrow().value, NodeValue::CalloutTitle));
        self.out.push_str(&format!("<{tag} class=\"md-co{tone}\"{line}{open}><{label} class=\"md-ct\">"));
        match title {
            Some(t) if !text_of(t).trim().is_empty() => self.children(t, depth),
            _ => escape(&c.default_title(), &mut self.out),
        }
        self.out.push_str(&format!("</{label}><div>"));
        for child in body {
            self.node(child, depth + 1);
        }
        self.out.push_str(&format!("</div></{tag}>"));
    }

    fn table<'a>(&mut self, node: &'a AstNode<'a>, t: &NodeTable, line: &str, depth: usize) {
        self.out.push_str(&format!("<div class=\"md-tw\"{line}><table>"));
        let mut body = false;
        for row in node.children() {
            let data = row.data.borrow();
            let NodeValue::TableRow(r) = &data.value else { continue };
            let cell = if r.header { "th" } else { "td" };
            if !r.header && !body {
                self.out.push_str("<tbody>");
                body = true;
            }
            self.out.push_str(if r.header { "<thead><tr>" } else { "<tr>" });
            for (i, c) in row.children().enumerate() {
                let align = match t.alignments.get(i) {
                    Some(TableAlignment::Right) => " class=\"md-r\"",
                    Some(TableAlignment::Center) => " class=\"md-c\"",
                    _ => "",
                };
                self.wrap(c, depth + 2, &format!("<{cell}{align}>"), &format!("</{cell}>"));
            }
            self.out.push_str(if r.header { "</tr></thead>" } else { "</tr>" });
        }
        self.out.push_str(if body { "</tbody></table></div>" } else { "</table></div>" });
    }

    fn code_block(&mut self, info: &str, source: &str, line: &str) {
        let language = info.split([' ', ',', '{']).next().unwrap_or_default();
        if language.eq_ignore_ascii_case("mermaid") {
            return self.diagram(source, line);
        }
        if language.eq_ignore_ascii_case("math") {
            return self.formula(source, line);
        }
        self.out.push_str(&format!("<div class=\"md-cd\"{line}>"));
        if self.opts.interactive {
            let copy = self.word("Copia", "Copy");
            let label = if language.is_empty() { copy.into() } else { escaped(language) };
            self.part(format!("<button type=\"button\" class=\"md-cl\" data-copy title=\"{copy}\">{label}</button>"));
        } else if !language.is_empty() {
            self.out.push_str(&format!("<span class=\"md-cl\">{}</span>", escaped(language)));
        }
        self.out.push_str("<pre><code>");
        self.out.push_str(&code::highlight(source, language));
        self.out.push_str("</code></pre></div>");
    }

    fn text(&mut self, text: &str, at_start: bool) {
        let mut from = 0;
        for (a, b) in find_tags(text, at_start) {
            escape(&text[from..a], &mut self.out);
            let html = format!("<span class=\"md-tag\" data-tag=\"{}\">{}</span>", escaped(&clean_tag(&text[a..b])), escaped(&text[a..b]));
            self.out.push_str(&html);
            from = b;
        }
        escape(&text[from..], &mut self.out);
    }

    fn failed(&mut self, what: &str, reason: &str, source: &str, line: &str) {
        let html =
            format!("<div class=\"md-err\"{line}><strong>{what}</strong><p>{}</p><pre>{}</pre></div>", escaped(reason), escaped(source));
        self.out.push_str(&html);
    }

    fn formula(&mut self, tex: &str, line: &str) {
        match figures::math(tex, true) {
            Ok(svg) => self.part(format!("<div class=\"md-fx\"{line} role=\"img\" aria-label=\"{}\">{svg}</div>", escaped(tex.trim()))),
            Err(reason) => self.failed(self.word("Formula non valida", "Invalid formula"), &reason, tex, line),
        }
    }

    fn diagram(&mut self, source: &str, line: &str) {
        match figures::diagram(source, self.opts.theme) {
            Ok(d) => self.part(format!(
                "<div class=\"md-dia\"{line}><img src=\"{}\" width=\"{:.0}\" height=\"{:.0}\" alt=\"{}\"></div>",
                d.src,
                d.width,
                d.height,
                escaped(source.trim())
            )),
            Err(reason) => self.failed(self.word("Diagramma non valido", "Invalid diagram"), &reason, source, line),
        }
    }

    fn image(&mut self, url: &str, alt: &str) {
        let web = safe_url(url) && !url.trim_start().to_ascii_lowercase().starts_with("mailto:");
        let source = match url.strip_prefix(FILE_SCHEME) {
            Some(id) => (self.opts.file)(id).map(Cow::Owned),
            None => (web && self.opts.remote_images).then_some(Cow::Borrowed(url)),
        };
        match source {
            Some(src) => self.part(format!("<img class=\"md-img\" src=\"{}\" alt=\"{}\" loading=\"lazy\">", escaped(&src), escaped(alt))),
            None => {
                let why = if web {
                    self.word("Immagine web non caricata", "Web image not loaded")
                } else {
                    self.word("Immagine non disponibile", "Image not available")
                };
                let colon = if alt.is_empty() { "" } else { ": " };
                self.out.push_str(&format!("<span class=\"md-noimg\" title=\"{}\">{why}{colon}{}</span>", escaped(url), escaped(alt)));
            }
        }
    }

    fn embed(&mut self, title: &str, text: &str) {
        let arena = Arena::new();
        let root = parse_document(&arena, text, &options());
        self.out.push_str(&format!("<div class=\"md-embed\"><a class=\"md-wl\" data-note=\"{0}\">{0}</a>", escaped(title)));
        self.embedded = true;
        self.children(root, 1);
        self.embedded = false;
        self.out.push_str("</div>");
    }

    fn footnotes(&mut self) {
        let notes = std::mem::take(&mut self.footnotes);
        if notes.is_empty() {
            return;
        }
        self.out.push_str("<section class=\"md-fns\"><ol>");
        for (name, body) in notes {
            self.out.push_str(&format!("<li data-fd=\"{}\">{body}</li>", escaped(&name)));
        }
        self.out.push_str("</ol></section>");
    }
}

#[cfg(test)]
mod tests {
    use super::{super::theme::Accent, *};

    fn html_with(text: &str, remote: bool) -> String {
        let opts = RenderOptions {
            theme: Theme { accent: Accent::Petrolio, dark: false },
            lang: Lang::It,
            remote_images: remote,
            file: &|id| (id == "abc").then(|| format!("http://file.localhost/{id}")),
            exists: &|key| key == "nota vera",
            embed: &|key| (key == "nota vera").then(|| "Testo con ![[Nota vera]]\n\n- [ ] x".into()),
            interactive: true,
        };
        render(text, &opts).0
    }

    fn html(text: &str) -> String {
        html_with(text, false)
    }

    /// Every `(tag, attribute, value)` of the output, read as a browser would.
    fn attributes(html: &str) -> Vec<(String, String, String)> {
        let mut out = Vec::new();
        for tag in html.split('<').skip(1).filter(|t| !t.starts_with('/')) {
            let name: String = tag.chars().take_while(char::is_ascii_alphanumeric).collect();
            out.push((name.clone(), String::new(), String::new()));
            let mut rest = &tag[name.len()..];
            while let Some((attribute, after)) = rest.split_once("=\"") {
                let Some((value, after)) = after.split_once('"') else { break };
                if attribute.contains('>') {
                    break;
                }
                let key = attribute.split_whitespace().last().unwrap_or_default();
                out.push((name.clone(), key.to_owned(), value.to_owned()));
                rest = after;
            }
        }
        out
    }

    #[test]
    fn hostile_html_is_removed() {
        for bad in [
            "<script>alert(1)</script>",
            "<img src=x onerror=alert(1)>",
            "<a href=\"javascript:alert(1)\">x</a>",
            "[x](javascript:alert(1))",
            "[x](<data:text/html,x>)",
            "<svg onload=alert(1)></svg>",
            "<iframe src=\"https://example.com\"></iframe>",
            "<style>*{display:none}</style>",
            "<div style=\"position:fixed;inset:0\">x</div>",
            "<div id=\"app\" class=\"scrim\">x</div>",
            "<form action=\"https://example.com\"><input name=q></form>",
            "<b onclick=\"alert(1)\">x</b>",
            "<math><mtext><table><mglyph><style><img src=x onerror=alert(1)>",
            "![x](javascript:alert(1))",
            "![x\" onerror=\"alert(1)](https://example.com/a.png)",
            "[[x\" onclick=\"alert(1)]]",
            "$x\" onclick=\"alert(1)$",
            "# x\" onclick=\"alert(1)",
            "- [ ] x\" onclick=\"alert(1)",
            "```x\" onclick=\"alert(1)\ny\n```",
        ] {
            for remote in [false, true] {
                let out = html_with(bad, remote);
                for (tag, key, value) in attributes(&out) {
                    let fine = !matches!(tag.as_str(), "script" | "style" | "iframe" | "form" | "object")
                        && !key.starts_with("on")
                        && key != "id"
                        && (key != "style" || tag == "svg")
                        && !value.contains("scrim")
                        && (!matches!(key.as_str(), "href" | "src") || safe_url(&value));
                    assert!(fine, "{bad} gives <{tag} {key}={value}> in {out}");
                }
            }
        }
    }

    #[test]
    fn web_images_load_only_when_allowed() {
        let md = "![a](https://example.com/a.png)";
        assert!(!html(md).contains("<img"));
        assert!(html_with(md, true).contains("<img"));
        for raw in ["<img src=\"https://example.com/a.png\">", "<img src=\"//example.com/a.png\">"] {
            assert!(!html_with(raw, true).contains("example.com"), "HTML in a note never loads a picture");
        }
        assert!(html("![a](attachment:abc)").contains("src=\"http://file.localhost/abc\""));
        assert!(html("![a](attachment:no)").contains("md-noimg"));
    }

    #[test]
    fn links_to_notes_show_when_the_note_is_missing() {
        let found = html("[[Nota vera]]");
        assert!(found.contains("data-note=\"Nota vera\"") && !found.contains("md-miss"), "{found}");
        assert!(html("[[Nota persa|qui]]").contains("md-miss"));
    }

    #[test]
    fn embedded_notes_do_not_recurse_or_tick() {
        let out = html("![[Nota vera]]");
        assert_eq!(out.matches("md-embed").count(), 1);
        assert!(out.contains("disabled") && !out.contains("data-t="), "{out}");
    }

    #[test]
    fn tasks_carry_their_line() {
        let out = html("testo\n\n- [x] uno\n- [ ] due");
        assert!(out.contains("data-t=\"2\" checked") && out.contains("data-t=\"3\">"), "{out}");
    }

    #[test]
    fn forged_markers_disappear() {
        assert!(!html("<i class=\"md-x\" data-x=\"7\"></i>").contains("md-x"));
        assert!(!html("<i class=\"md-x\" data-x=\"zero\"></i>").contains("md-x"));
    }

    #[test]
    fn blocks_look_as_expected() {
        assert!(html("| a | b |\n| --- | ---: |\n| 1 | 2 |").contains("<td class=\"md-r\">2</td>"));
        let co = html("> [!WARNING] Attento\n> Testo");
        assert!(co.contains("md-warn") && co.contains("Attento") && co.contains("Testo"), "{co}");
        assert!(html("> [!tip]- Chiuso\n> x").contains("<details"));
        assert!(html("testo[^1]\n\n[^1]: nota").contains("data-fd=\"1\""));
        assert!(html("==ciao== ~~no~~").contains("<mark>ciao</mark>"));
        assert!(html("$$\nx^2\n$$").contains("md-fx"));
        assert!(html("```mermaid\npie\n \"a\": 1\n```").contains("data:image/svg+xml"));
        assert!(html("<details><summary>Titolo</summary>\n\n**testo**\n\n</details>").contains("<summary>Titolo</summary>"));
        assert!(html("Premi <kbd>Invio</kbd>").contains("<kbd>Invio</kbd>"));
    }

    #[test]
    fn deep_nesting_is_flattened() {
        assert!(html(&format!("{}testo", "> ".repeat(5_000))).contains("testo"));
        let _ = html(&"<div>".repeat(20_000));
        let _ = html(&format!("{}x{}", "*a ".repeat(3_000), "*".repeat(3_000)));
    }
}
