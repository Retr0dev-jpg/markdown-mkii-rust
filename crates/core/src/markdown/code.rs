//! Syntax highlighting, reduced to the few classes the interface colours.

use std::sync::LazyLock;

use syntect::parsing::{ParseState, Scope, ScopeStack, SyntaxSet};

use super::html::escape;

static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_newlines);

static CLASSES: LazyLock<Vec<(Scope, &'static str)>> = LazyLock::new(|| {
    [
        ("comment", "t-m"),
        ("string", "t-s"),
        ("constant.character", "t-s"),
        ("constant.other.symbol", "t-s"),
        ("constant", "t-n"),
        ("keyword.operator", ""),
        ("keyword", "t-k"),
        ("storage", "t-k"),
        ("entity.name", "t-f"),
        ("entity.other.attribute-name", "t-n"),
        ("support", "t-f"),
        ("variable.function", "t-f"),
        ("markup.heading", "t-k"),
        ("markup.inserted", "t-s"),
        ("markup.deleted", "t-n"),
    ]
    .into_iter()
    .map(|(scope, class)| (Scope::new(scope).expect("the scope name is valid"), class))
    .collect()
});

/// Beyond this size the block is shown without colours: typing must stay fluid.
const LIMIT: usize = 120_000;

fn class(stack: &ScopeStack) -> &'static str {
    for scope in stack.as_slice().iter().rev() {
        for (prefix, class) in CLASSES.iter() {
            if prefix.is_prefix_of(*scope) {
                return class;
            }
        }
    }
    ""
}

/// Names people write that the syntax set knows under another one.
fn alias(language: &str) -> &str {
    match language.to_ascii_lowercase().as_str() {
        "csharp" => "cs",
        "shell" | "console" | "zsh" => "sh",
        "golang" => "go",
        "jsonc" | "json5" => "json",
        "docker" => "dockerfile",
        "objectivec" | "objc" => "m",
        _ => language,
    }
}

/// Escaped HTML of `code`, with a `<span>` around every coloured part.
pub fn highlight(code: &str, language: &str) -> String {
    let mut out = String::with_capacity(code.len() * 2);
    let known = code.len() <= LIMIT && !language.is_empty();
    let Some(syntax) = known.then(|| SYNTAXES.find_syntax_by_token(alias(language))).flatten() else {
        escape(code, &mut out);
        return out;
    };
    let mut state = ParseState::new(syntax);
    let mut stack = ScopeStack::new();
    for line in code.split_inclusive('\n') {
        let Ok(parsed) = state.parse_line(line, &SYNTAXES) else {
            escape(line, &mut out);
            continue;
        };
        let mut from = 0;
        for (at, op) in &parsed {
            push(&line[from..*at], class(&stack), &mut out);
            from = *at;
            if stack.apply(op).is_err() {
                break;
            }
        }
        push(&line[from..], class(&stack), &mut out);
    }
    out
}

fn push(text: &str, class: &str, out: &mut String) {
    if text.is_empty() {
        return;
    }
    if class.is_empty() || text.trim().is_empty() {
        return escape(text, out);
    }
    out.push_str("<span class=\"");
    out.push_str(class);
    out.push_str("\">");
    escape(text, out);
    out.push_str("</span>");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_the_usual_parts_and_escapes() {
        let html = highlight("fn main() { // <ciao>\n    let x = \"a\";\n}\n", "rust");
        assert!(html.contains("<span class=\"t-m\">"), "{html}");
        assert!(html.contains("&lt;ciao&gt;"));
        assert!(html.contains("t-k") && html.contains("t-s"));
    }

    #[test]
    fn common_languages_are_known() {
        let languages = [
            "rust",
            "js",
            "ts",
            "tsx",
            "python",
            "c",
            "cpp",
            "cs",
            "java",
            "kotlin",
            "swift",
            "go",
            "json",
            "toml",
            "yaml",
            "html",
            "css",
            "sql",
            "bash",
            "dockerfile",
            "diff",
            "csharp",
            "javascript",
            "typescript",
            "shell",
            "yml",
            "golang",
        ];
        for language in languages {
            assert!(SYNTAXES.find_syntax_by_token(alias(language)).is_some(), "{language}");
        }
    }

    #[test]
    fn unknown_languages_stay_plain() {
        assert_eq!(highlight("a < b", "boh"), "a &lt; b");
    }
}
