//! Remove comments (and optionally Python docstrings) with tree-sitter, keeping every newline
//! so line N of the result is line N of the original.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

use tree_sitter::{Language, Node, Parser, Tree};

/// Ok(stripped) keeps the original line count. Err(message) = leave the file unchanged and warn.
/// Unknown language -> Ok(source.to_string()).
pub fn strip_comments(source: &str, language: &str, docstrings: bool) -> Result<String, String> {
    let Some(tree) = parse(language, source)? else { return Ok(source.to_string()) };
    if tree.root_node().has_error() {
        return Err("syntax error; left unchanged".into());
    }
    let ranges = removable(&tree, source, docstrings && language == "python");
    if ranges.is_empty() {
        return Ok(source.to_string());
    }
    let out = remove(source, &ranges);
    let reparsed = parse(language, &out)?.expect("grammar exists: it parsed the original");
    if reparsed.root_node().has_error() {
        return Err("stripping comments would break the syntax; left unchanged".into());
    }
    Ok(out)
}

fn grammar(id: &str) -> Option<Language> {
    Some(match id {
        "python" => tree_sitter_python::LANGUAGE.into(),
        "javascript" => tree_sitter_javascript::LANGUAGE.into(),
        "typescript" => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        "tsx" => tree_sitter_typescript::LANGUAGE_TSX.into(),
        "c" => tree_sitter_c::LANGUAGE.into(),
        "cpp" => tree_sitter_cpp::LANGUAGE.into(),
        "go" => tree_sitter_go::LANGUAGE.into(),
        "rust" => tree_sitter_rust::LANGUAGE.into(),
        "java" => tree_sitter_java::LANGUAGE.into(),
        "csharp" => tree_sitter_c_sharp::LANGUAGE.into(),
        "css" => tree_sitter_css::LANGUAGE.into(),
        "html" => tree_sitter_html::LANGUAGE.into(),
        "bash" => tree_sitter_bash::LANGUAGE.into(),
        "ruby" => tree_sitter_ruby::LANGUAGE.into(),
        "php" => tree_sitter_php::LANGUAGE_PHP.into(),
        "kotlin" => tree_sitter_kotlin_ng::LANGUAGE.into(),
        "swift" => tree_sitter_swift::LANGUAGE.into(),
        _ => return None,
    })
}

thread_local! {
    // One parser per language per thread: building a parser per file was v3.2's main cost.
    static PARSERS: RefCell<HashMap<String, Parser>> = RefCell::new(HashMap::new());
}

/// Ok(None) = no grammar for this language.
fn parse(id: &str, source: &str) -> Result<Option<Tree>, String> {
    PARSERS.with_borrow_mut(|parsers| {
        if !parsers.contains_key(id) {
            let Some(lang) = grammar(id) else { return Ok(None) };
            let mut parser = Parser::new();
            parser.set_language(&lang).map_err(|e| format!("{id} grammar: {e}"))?;
            parsers.insert(id.to_string(), parser);
        }
        let parser = parsers.get_mut(id).expect("inserted above");
        parser.parse(source, None).map(Some).ok_or_else(|| "parser gave up; left unchanged".to_string())
    })
}

/// Byte ranges to remove, in order and non-overlapping. Iterative walk: deep nesting must not overflow the stack.
fn removable(tree: &Tree, source: &str, docstrings: bool) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut cursor = tree.walk();
    loop {
        let node = cursor.node();
        let remove = is_comment(node, source) || (docstrings && is_docstring(node, source));
        if remove {
            ranges.push(node.byte_range());
        }
        if !remove && cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return ranges;
            }
        }
    }
}

/// Line indexes that end inside a multi-line string or heredoc: their blank lines and trailing spaces are data.
pub(crate) fn literal_lines(source: &str, language: &str) -> HashSet<usize> {
    let mut lines = HashSet::new();
    let Ok(Some(tree)) = parse(language, source) else { return lines };
    let mut cursor = tree.walk();
    loop {
        let node = cursor.node();
        let (first, last) = (node.start_position().row, node.end_position().row);
        let literal = is_literal(node);
        if literal {
            lines.extend(first..last);
        }
        if first < last && !literal && cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return lines;
            }
        }
    }
}

fn is_comment(node: Node, source: &str) -> bool {
    let shebang = node.start_byte() == 0 && source.starts_with("#!");
    node.is_named() && node.kind().ends_with("comment") && !shebang && !inside_literal(node)
}

fn is_literal(node: Node) -> bool {
    ["string", "heredoc", "nowdoc"].iter().any(|k| node.kind().contains(k))
}

/// Some grammars report comment-looking text inside a value as a comment (HTML: `title="<!-- x -->"`, Ruby: `#\{x}`
/// in a heredoc).
fn inside_literal(node: Node) -> bool {
    let mut p = node.parent();
    while let Some(n) = p {
        if is_literal(n) || n.kind().contains("attribute_value") {
            return true;
        }
        p = n.parent();
    }
    false
}

/// First statement (comments aside) of a module, class body or function body that is a bare string.
fn is_docstring(node: Node, source: &str) -> bool {
    if node.kind() != "expression_statement" || node.named_child_count() != 1 {
        return false;
    }
    if node.named_child(0).is_none_or(|c| c.kind() != "string") {
        return false;
    }
    // f"..." and b"..." are ordinary expressions, not docstrings.
    if source[node.byte_range()].chars().take_while(char::is_ascii_alphabetic).any(|c| "fFbB".contains(c)) {
        return false;
    }
    let mut prev = node.prev_named_sibling();
    while let Some(p) = prev.filter(|p| p.kind() == "comment") {
        prev = p.prev_named_sibling();
    }
    // A docstring that is a block's only statement must stay: removing it leaves an empty body,
    // which tree-sitter accepts but Python does not.
    let mut next = node.next_named_sibling();
    while let Some(n) = next.filter(|n| n.kind() == "comment") {
        next = n.next_named_sibling();
    }
    let Some(parent) = node.parent() else { return false };
    if parent.kind() == "block" && next.is_none() {
        return false;
    }
    prev.is_none()
        && (parent.kind() == "module"
            || (parent.kind() == "block"
                && parent.parent().is_some_and(|g| matches!(g.kind(), "function_definition" | "class_definition"))))
}

fn remove(source: &str, ranges: &[Range<usize>]) -> String {
    let mut out = String::with_capacity(source.len());
    let mut pos = 0;
    for r in ranges {
        out.push_str(&source[pos..r.start]);
        let removed = &source[r.clone()];
        let before = source[..r.start].chars().next_back();
        let after = source[r.end..].chars().next();
        let newlines = removed.matches('\n').count();
        // `a/*x*/b` must not become `ab`.
        if newlines == 0 && before.is_some_and(|c| !c.is_whitespace()) && after.is_some_and(|c| !c.is_whitespace()) {
            out.push(' ');
        }
        if after.is_none_or(|c| c == '\n') || removed.ends_with('\n') {
            let kept = out.trim_end_matches([' ', '\t']).len();
            out.truncate(kept);
        }
        out.extend(std::iter::repeat_n('\n', newlines));
        pos = r.end;
    }
    out.push_str(&source[pos..]);
    out
}
