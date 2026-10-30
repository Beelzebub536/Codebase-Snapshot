//! Per-file text cleanup: comments, blank lines, trailing whitespace, original line numbers.

use std::fmt::Write;

use crate::strip::strip_comments;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlankLines {
    Keep,
    /// At most one blank line in a row, none at the start or end.
    Collapse,
    Remove,
}

#[derive(Debug, Clone)]
pub struct TransformOptions {
    pub strip_comments: bool,
    pub strip_docstrings: bool,
    pub blank_lines: BlankLines,
    pub strip_trailing_whitespace: bool,
    pub line_numbers: bool,
}

impl Default for TransformOptions {
    fn default() -> Self {
        TransformOptions {
            strip_comments: true,
            strip_docstrings: false,
            blank_lines: BlankLines::Collapse,
            strip_trailing_whitespace: true,
            line_numbers: false,
        }
    }
}

/// Returns the text (ends with '\n' unless empty) and a warning message if stripping fell back.
pub fn transform(text: &str, language: Option<&str>, opts: &TransformOptions) -> (String, Option<String>) {
    let mut warning = None;
    let stripped = match language.filter(|_| opts.strip_comments) {
        Some(lang) => strip_comments(text, lang, opts.strip_docstrings).map_err(|e| warning = Some(e)).ok(),
        None => None,
    };
    let original: Vec<&str> = text.lines().collect();
    let blank = |l: &str| l.trim().is_empty();

    // (original line number, text). Stripping keeps line positions, so index i is original line i + 1.
    let mut lines: Vec<(usize, &str)> = Vec::new();
    for (i, line) in stripped.as_deref().unwrap_or(text).lines().enumerate() {
        if blank(line) && !original.get(i).is_none_or(|l| blank(l)) {
            continue; // only a comment was here
        }
        lines.push((i + 1, if opts.strip_trailing_whitespace { line.trim_end() } else { line }));
    }
    match opts.blank_lines {
        BlankLines::Keep => {}
        BlankLines::Remove => lines.retain(|(_, l)| !blank(l)),
        BlankLines::Collapse => {
            let mut kept: Vec<(usize, &str)> = Vec::with_capacity(lines.len());
            for (n, l) in lines {
                if blank(l) && kept.last().is_none_or(|(_, prev)| blank(prev)) {
                    continue;
                }
                kept.push((n, l));
            }
            while kept.last().is_some_and(|(_, l)| blank(l)) {
                kept.pop();
            }
            lines = kept;
        }
    }

    let width = original.len().to_string().len();
    let mut out = String::with_capacity(text.len());
    for (n, line) in lines {
        if opts.line_numbers {
            let _ = write!(out, "{n:>width$}");
            if !line.is_empty() {
                out.push_str("  ");
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    (out, warning)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str, lang: Option<&str>, f: impl FnOnce(&mut TransformOptions)) -> (String, Option<String>) {
        let mut o = TransformOptions::default();
        f(&mut o);
        transform(text, lang, &o)
    }

    #[test]
    fn comment_only_lines_vanish_but_blank_lines_follow_mode() {
        let src = "a()\n# c\n\n\nb()\n";
        assert_eq!(run(src, Some("python"), |_| {}).0, "a()\n\nb()\n");
        assert_eq!(run(src, Some("python"), |o| o.blank_lines = BlankLines::Keep).0, "a()\n\n\nb()\n");
        assert_eq!(run(src, Some("python"), |o| o.blank_lines = BlankLines::Remove).0, "a()\nb()\n");
    }

    #[test]
    fn line_numbers_are_original() {
        assert_eq!(run("a()\n# c\nb()\n", Some("python"), |o| o.line_numbers = true).0, "1  a()\n3  b()\n");
        let ten = "x = 1\n".repeat(10);
        assert!(run(&ten, Some("python"), |o| o.line_numbers = true).0.starts_with(" 1  x = 1\n"));
    }

    #[test]
    fn trailing_whitespace() {
        assert_eq!(run("a  \n", None, |_| {}).0, "a\n");
        assert_eq!(run("a  \n", None, |o| o.strip_trailing_whitespace = false).0, "a  \n");
    }

    #[test]
    fn leading_and_trailing_blank_lines_dropped() {
        assert_eq!(run("\n\na\n\n", None, |_| {}).0, "a\n");
        assert_eq!(run("\n\na\n\n", None, |o| o.blank_lines = BlankLines::Remove).0, "a\n");
        assert_eq!(run("\n\na\n\n", None, |o| o.blank_lines = BlankLines::Keep).0, "\n\na\n\n");
    }

    #[test]
    fn fallback_warning() {
        let (text, warning) = run("fn x( {", Some("rust"), |_| {});
        assert_eq!(text, "fn x( {\n");
        assert!(warning.is_some());
    }

    #[test]
    fn no_trailing_newline_input() {
        assert_eq!(run("a", None, |_| {}).0, "a\n");
        assert_eq!(run("", None, |_| {}).0, "");
    }
}
