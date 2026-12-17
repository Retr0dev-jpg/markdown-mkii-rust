//! Commands that rewrite a whole text. Each one takes the text and returns the new one.

use std::{cmp::Ordering, collections::HashSet};

use comrak::{
    Arena,
    nodes::{AstNode, NodeValue},
    parse_document,
};

use crate::{
    Error, Result,
    markdown::{options, slug, text_of},
};

fn lines_of<'a>(node: &'a AstNode<'a>) -> std::ops::Range<usize> {
    let p = node.data.borrow().sourcepos;
    p.start.line.saturating_sub(1)..p.end.line
}

/// Tidies spaces, blank lines and tables. What the preview shows does not change.
pub fn format(text: &str) -> String {
    let arena = Arena::new();
    let root = parse_document(&arena, text, &options());
    let source: Vec<&str> = text.lines().collect();
    let (mut fixed, mut headings, mut breaks, mut tables) = (HashSet::new(), HashSet::new(), HashSet::new(), Vec::new());
    for node in root.descendants() {
        match node.data.borrow().value {
            NodeValue::CodeBlock(_) | NodeValue::MathBlock(_) | NodeValue::HtmlBlock(_) | NodeValue::FrontMatter(_) => {
                fixed.extend(lines_of(node))
            }
            NodeValue::Paragraph => {
                fixed.extend(lines_of(node).filter(|l| source.get(*l).is_some_and(|s| s.contains("$$") || s.contains('`'))))
            }
            NodeValue::LineBreak => breaks.extend(lines_of(node)),
            // Underlined headings take two lines and stay as they are.
            NodeValue::Heading(_) if lines_of(node).len() == 1 && node.parent().is_some_and(|p| p.same_node(root)) => {
                headings.extend(lines_of(node))
            }
            NodeValue::Table(_) if node.parent().is_some_and(|p| p.same_node(root)) => tables.push(lines_of(node)),
            _ => {}
        }
    }

    let mut out: Vec<String> = Vec::with_capacity(source.len());
    let mut i = 0;
    while i < source.len() {
        let line = source[i];
        let trimmed = line.trim_end();
        let after_blank = out.last().is_none_or(String::is_empty);
        let beside_heading = headings.contains(&i) || i > 0 && headings.contains(&(i - 1));
        if beside_heading && !trimmed.is_empty() && !after_blank {
            out.push(String::new());
        }
        if let Some(table) = tables.iter().find(|t| t.start == i) {
            out.extend(align(&source[table.start..table.end.min(source.len())]));
            i = table.end.max(i + 1);
            continue;
        }
        if fixed.contains(&i) {
            out.push(line.to_owned());
        } else if !trimmed.is_empty() || !after_blank {
            // Two spaces at the end of a line are a line break.
            let end = if breaks.contains(&i) && !trimmed.ends_with('\\') { "  " } else { "" };
            out.push(format!("{trimmed}{end}"));
        }
        i += 1;
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    let mut out = out.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

/// The cells of a table row, with escaped bars kept inside their cell.
fn cells(row: &str) -> Vec<String> {
    let row = row.trim();
    let row = row.strip_prefix('|').unwrap_or(row);
    let (mut out, mut cell, mut escaped) = (Vec::new(), String::new(), false);
    for c in row.chars() {
        if c == '|' && !escaped {
            out.push(cell.trim().to_owned());
            cell.clear();
        } else {
            cell.push(c);
        }
        escaped = c == '\\' && !escaped;
    }
    if !cell.trim().is_empty() {
        out.push(cell.trim().to_owned());
    }
    out
}

fn align(rows: &[&str]) -> Vec<String> {
    let mut rows: Vec<Vec<String>> = rows.iter().map(|r| cells(r)).collect();
    let columns = rows.first().map_or(0, Vec::len);
    let width = |s: &str| s.chars().count();
    for row in &mut rows {
        row.resize(columns.max(row.len()), String::new());
    }
    let widths: Vec<usize> = (0..columns)
        .map(|c| rows.iter().enumerate().filter(|(i, _)| *i != 1).map(|(_, r)| width(&r[c])).max().unwrap_or(0).clamp(3, 60))
        .collect();
    let rule = rows.get(1).cloned().unwrap_or_default();
    let line = |i: usize, row: &Vec<String>| {
        let cells = row.iter().enumerate().map(|(c, cell)| {
            let size = widths.get(c).copied().unwrap_or(3);
            let mark = rule.get(c).map_or("", String::as_str);
            let (left, right) = (mark.starts_with(':'), mark.ends_with(':'));
            if i == 1 {
                let dashes = "-".repeat(size - usize::from(left) - usize::from(right));
                return format!("{}{dashes}{}", if left { ":" } else { "" }, if right { ":" } else { "" });
            }
            let space = size.saturating_sub(width(cell));
            match (left, right) {
                (false, true) => format!("{}{cell}", " ".repeat(space)),
                (true, true) => format!("{}{cell}{}", " ".repeat(space / 2), " ".repeat(space - space / 2)),
                _ => format!("{cell}{}", " ".repeat(space)),
            }
        });
        format!("| {} |", cells.collect::<Vec<_>>().join(" | "))
    };
    rows.iter().enumerate().map(|(i, row)| line(i, row)).collect()
}

/// `1.2. Title` without its number, or the same text.
fn unnumbered(title: &str) -> &str {
    let rest = title.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
    let number = &title[..title.len() - rest.len()];
    if number.contains('.') && number.starts_with(|c: char| c.is_ascii_digit()) && rest.starts_with(' ') {
        rest.trim_start()
    } else {
        title
    }
}

/// Numbers the headings below the title (1. 1.1. …). Run on a text already numbered, it removes the numbers.
pub fn number_headings(text: &str) -> String {
    let arena = Arena::new();
    let root = parse_document(&arena, text, &options());
    let mut lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
    let mut plain = lines.clone();
    let mut counters = [0usize; 7];
    for node in root.children() {
        let level = match node.data.borrow().value {
            NodeValue::Heading(ref h) if h.level > 1 && !h.setext => h.level as usize,
            _ => continue,
        };
        let line = lines_of(node).start;
        let Some(source) = lines.get(line).cloned() else { continue };
        let Some((marks, title)) = source.split_once(' ') else { continue };
        counters[level] += 1;
        counters[level + 1..].fill(0);
        let number: Vec<String> = counters[2..=level].iter().skip_while(|n| **n == 0).map(|n| n.max(&1).to_string()).collect();
        let title = unnumbered(title.trim_start());
        lines[line] = format!("{marks} {}. {title}", number.join("."));
        plain[line] = format!("{marks} {title}");
    }
    let numbered = lines.join("\n");
    if numbered == text { plain.join("\n") } else { numbered }
}

const TOC_OPEN: &str = "<!-- toc -->";
const TOC_CLOSE: &str = "<!-- /toc -->";

/// Adds a list of links to the headings at `line`, or updates the one already there.
pub fn table_of_contents(text: &str, line: usize) -> String {
    let arena = Arena::new();
    let root = parse_document(&arena, text, &options());
    let mut toc = format!("{TOC_OPEN}\n");
    let headings: Vec<(usize, String)> = root
        .children()
        .filter_map(|n| match n.data.borrow().value {
            NodeValue::Heading(ref h) if h.level > 1 => Some((h.level as usize, text_of(n).trim().to_owned())),
            _ => None,
        })
        .collect();
    let top = headings.iter().map(|h| h.0).min().unwrap_or(2);
    for (level, title) in &headings {
        let label = title.replace('[', "\\[").replace(']', "\\]");
        toc.push_str(&format!("{}- [{label}](#{})\n", "  ".repeat(level - top), slug(title)));
    }
    toc.push_str(TOC_CLOSE);
    if let Some(start) = text.find(TOC_OPEN)
        && let Some(end) = text[start..].find(TOC_CLOSE)
    {
        return format!("{}{toc}{}", &text[..start], &text[start + end + TOC_CLOSE.len()..]);
    }
    insert_block(text, line, &toc)
}

/// Puts a block on its own lines, with a blank line on both sides.
fn insert_block(text: &str, line: usize, block: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let (before, after) = lines.split_at(line.min(lines.len()));
    let (before, after) = (before.join("\n"), after.join("\n"));
    let mut out = before.trim_end().to_owned();
    if !out.is_empty() {
        out.push_str("\n\n");
    }
    out.push_str(block);
    out.push('\n');
    if !after.trim().is_empty() {
        out.push('\n');
        out.push_str(after.trim_start_matches('\n'));
    }
    out
}

/// Turns comma, semicolon or tab separated values into a Markdown table.
pub fn csv_to_table(csv: &str) -> Result<String> {
    let first = csv.lines().next().unwrap_or_default();
    let delimiter = b"\t;,".iter().copied().max_by_key(|d| first.bytes().filter(|b| b == d).count()).unwrap_or(b',');
    let mut reader = csv::ReaderBuilder::new().has_headers(false).flexible(true).delimiter(delimiter).from_reader(csv.trim().as_bytes());
    let mut rows: Vec<Vec<String>> = Vec::new();
    for record in reader.records() {
        let record = record.map_err(|e| Error::Invalid(e.to_string()))?;
        rows.push(record.iter().map(|c| c.split_whitespace().collect::<Vec<_>>().join(" ").replace('|', "\\|")).collect());
    }
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    if columns == 0 {
        return Err(Error::Invalid("no data".into()));
    }
    for row in &mut rows {
        row.resize(columns, String::new());
    }
    rows.insert(1, vec!["---".into(); columns]);
    let rows: Vec<String> = rows.iter().map(|r| format!("| {} |", r.join(" | "))).collect();
    Ok(align(&rows.iter().map(String::as_str).collect::<Vec<_>>()).join("\n"))
}

/// A cell as a number, with Italian or English separators, units and currency signs ignored.
fn number(cell: &str) -> Option<f64> {
    let mut s: String = cell.chars().filter(|c| !c.is_whitespace() && !"€$£%*_`".contains(*c)).collect();
    match (s.rfind(','), s.rfind('.')) {
        (Some(c), Some(d)) if c > d => s = s.replace('.', "").replace(',', "."),
        (Some(_), Some(_)) => s = s.replace(',', ""),
        (Some(_), None) => s = s.replace(',', "."),
        _ => {}
    }
    s.parse().ok().filter(|n: &f64| n.is_finite())
}

/// The column of a table row where the cursor is. `at` counts UTF-16 units, as editors do.
pub fn column_at(row: &str, at: usize) -> usize {
    let mut units = 0;
    let before: String = row
        .chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= at
        })
        .collect();
    let bars = |s: &str| {
        let mut escaped = false;
        s.chars()
            .filter(|&c| {
                let bar = c == '|' && !escaped;
                escaped = c == '\\' && !escaped;
                bar
            })
            .count()
    };
    let first = usize::from(row.trim_start().starts_with('|'));
    bars(&before).saturating_sub(first).min(cells(row).len().saturating_sub(1))
}

/// Sorts the table at `line` by `column`; a second run reverses the order.
pub fn sort_table(text: &str, line: usize, column: usize) -> Result<String> {
    let arena = Arena::new();
    let root = parse_document(&arena, text, &options());
    let table = root
        .descendants()
        .find(|n| matches!(n.data.borrow().value, NodeValue::Table(_)) && lines_of(n).contains(&line))
        .map(lines_of)
        .ok_or_else(|| Error::Invalid("no table here".into()))?;
    let mut lines: Vec<&str> = text.split('\n').collect();
    let end = table.end.min(lines.len());
    let rows = &mut lines[(table.start + 2).min(end)..end];
    let key = |row: &str| cells(row).get(column).cloned().unwrap_or_default();
    let compare = |a: &&str, b: &&str| {
        let (a, b) = (key(a), key(b));
        match (number(&a), number(&b)) {
            (Some(x), Some(y)) => x.total_cmp(&y),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            _ => a.to_lowercase().cmp(&b.to_lowercase()),
        }
    };
    if rows.is_sorted_by(|a, b| compare(a, b) != Ordering::Greater) {
        rows.sort_by(|a, b| compare(b, a));
    } else {
        rows.sort_by(compare);
    }
    Ok(lines.join("\n"))
}

/// The parts of a presentation: split at the horizontal lines or, without any, at the main headings.
pub fn slides(text: &str) -> Vec<String> {
    let arena = Arena::new();
    let root = parse_document(&arena, text, &options());
    let lines: Vec<&str> = text.split('\n').collect();
    let mut start = 0;
    let (mut rules, mut headings) = (Vec::new(), Vec::new());
    for node in root.children() {
        match node.data.borrow().value {
            NodeValue::FrontMatter(_) => start = lines_of(node).end,
            NodeValue::ThematicBreak(_) => rules.push(lines_of(node).start),
            NodeValue::Heading(ref h) if h.level <= 2 => headings.push(lines_of(node).start),
            _ => {}
        }
    }
    let by_rule = !rules.is_empty();
    let mut out = Vec::new();
    for at in if by_rule { rules } else { headings }.into_iter().chain([lines.len()]) {
        let slide = lines[start.min(at)..at].join("\n");
        if !slide.trim().is_empty() {
            out.push(slide.trim().to_owned());
        }
        start = if by_rule { at + 1 } else { at };
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::{
        Lang, RenderOptions, render,
        theme::{Accent, Theme},
    };

    fn html(text: &str) -> String {
        let opts = RenderOptions {
            theme: Theme { accent: Accent::Petrolio, dark: false },
            lang: Lang::It,
            remote_images: false,
            file: &|_| None,
            exists: &|_| true,
            embed: &|_| None,
            interactive: false,
        };
        let html = render(text, &opts).0;
        // Formatting moves lines, so the line numbers are left out of the comparison.
        html.split(" data-l=\"").enumerate().map(|(i, p)| if i == 0 { p } else { p.split_once('"').map_or("", |x| x.1) }).collect()
    }

    const MESSY: &str = "---\ntitle: x  \n\n\nk: v\n---\n# Titolo   \ntesto con a capo  \nseconda riga   \n\n\n\n- uno  \n- due\n  ```\n  codice  \n\n\n  fine\n  ```\n## Altro\n| a | bb \\| c |\n|:-:|--:|\n| 1 | 2 |\n| lungo testo | 3\n\n$$\nx\n\n$$\n> cita   \n> ancora\n\nSetext\n===\nfine\n\n\n";

    #[test]
    fn formatting_does_not_change_the_preview() {
        let out = format(MESSY);
        assert_eq!(html(&out), html(MESSY), "{out}");
        assert_eq!(format(&out), out, "running it twice changes nothing");
        assert!(out.contains("testo con a capo  \nseconda riga\n\n- uno\n- due\n"), "{out}");
        assert!(out.contains("|      a      | bb \\| c |\n| :---------: | ------: |\n|      1      |       2 |"), "{out}");
        assert!(out.contains("  codice  \n\n\n  fine"), "code stays as it is");
        assert_eq!(format(""), "");
    }

    #[test]
    fn headings_are_numbered_and_back() {
        let text = "# T\n\n## Uno\n\n### A\n\n### B\n\n## Due\n\n```\n## no\n```\n\n### C";
        let numbered = "# T\n\n## 1. Uno\n\n### 1.1. A\n\n### 1.2. B\n\n## 2. Due\n\n```\n## no\n```\n\n### 2.1. C";
        assert_eq!(number_headings(text), numbered);
        assert_eq!(number_headings(numbered), text);
        assert_eq!(number_headings("## 3. Uno\n\n## 2024 in breve"), "## 1. Uno\n\n## 2. 2024 in breve");
    }

    #[test]
    fn the_table_of_contents_is_added_then_updated() {
        let text = "# T\n\nintro\n\n## Città e Più!\n\n### Sotto";
        let with = table_of_contents(text, 2);
        assert_eq!(
            with,
            "# T\n\n<!-- toc -->\n- [Città e Più!](#città-e-più)\n  - [Sotto](#sotto)\n<!-- /toc -->\n\nintro\n\n## Città e Più!\n\n### Sotto"
        );
        let updated = table_of_contents(&with.replace("### Sotto", "### Nuovo"), 0);
        assert!(updated.contains("- [Nuovo](#nuovo)") && updated.matches("<!-- toc -->").count() == 1);
        assert!(html(&with).contains("data-to=\"città-e-più\"") && html(&with).contains("data-h=\"città-e-più\""), "{}", html(&with));
    }

    #[test]
    fn csv_becomes_a_table() {
        assert_eq!(
            csv_to_table("Nome;Costo\n\"Rossi; Anna\";3,50\nx|y").unwrap(),
            "| Nome        | Costo |\n| ----------- | ----- |\n| Rossi; Anna | 3,50  |\n| x\\|y        |       |"
        );
        assert!(csv_to_table("  ").is_err());
    }

    #[test]
    fn tables_sort_by_number_or_text() {
        let text = "x\n\n| n | v |\n| - | - |\n| b | 10 € |\n| a | 9,5 € |\n| c | 1.200 € |\n\nfine";
        let sorted = sort_table(text, 5, 1).unwrap();
        assert!(
            sorted.contains("| a | 9,5 € |\n| b | 10 € |\n| c |") || sorted.contains("| c | 1.200 € |\n| a | 9,5 € |\n| b |"),
            "{sorted}"
        );
        assert_eq!([0, 3, 6, 99].map(|at| column_at("| 🎉 | b |", at)), [0, 0, 1, 1]);
        assert_eq!([0, 3, 99].map(|at| column_at(r"a\|b | c", at)), [0, 0, 1]);
        let by_name = sort_table(text, 4, 0).unwrap();
        assert!(by_name.contains("| a | 9,5 € |\n| b | 10 € |\n| c | 1.200 € |\n\nfine"));
        assert!(sort_table(&by_name, 4, 0).unwrap().contains("| c | 1.200 € |\n| b | 10 € |\n| a |"));
        assert!(sort_table(text, 0, 0).is_err());
    }

    #[test]
    fn slides_split_at_lines_or_headings() {
        assert_eq!(slides("---\na: 1\n---\n# A\n\n---\n\nB\n\n```\n---\n```"), ["# A", "B\n\n```\n---\n```"]);
        assert_eq!(slides("# A\n\nx\n\n## B\n\ny"), ["# A\n\nx", "## B\n\ny"]);
        assert_eq!(slides(""), [""]);
    }
}
