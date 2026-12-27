//! Output formats. Each file block is rendered on its own so files can be rendered in parallel.

use std::collections::{HashMap, HashSet};
use std::io::{self, Write};

use crate::Decision;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Markdown,
    Xml,
    Text,
    Json,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Format::Markdown => "md",
            Format::Xml => "xml",
            Format::Text => "txt",
            Format::Json => "json",
        }
    }
}

/// Backtick fence one longer than the longest backtick run in `content` (minimum 3).
pub fn fence(content: &str) -> String {
    let longest = content.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    "`".repeat(longest.max(2) + 1)
}

/// Included files plus excluded folders (marked " [excluded]"), drawn with ├── └── │.
/// A folder is drawn only if something inside it is.
pub fn tree_text(root_name: &str, decisions: &[Decision]) -> String {
    let parent = |p: &str| p.rsplit_once('/').map_or("", |(dir, _)| dir).to_string();
    let mut shown: Vec<(&str, bool, bool)> = Vec::new(); // (path, is_dir, excluded)
    let mut wanted: HashSet<String> = HashSet::new();
    for d in decisions.iter().rev() {
        let e = d.entry;
        let visible = if e.is_dir { !d.included || wanted.contains(&e.path) } else { d.included };
        if visible {
            shown.push((&e.path, e.is_dir, e.is_dir && !d.included));
            wanted.insert(parent(&e.path));
        }
    }
    shown.reverse();

    let mut last_child: HashMap<String, usize> = HashMap::new();
    for (i, (path, _, _)) in shown.iter().enumerate() {
        last_child.insert(parent(path), i);
    }
    let is_last: HashMap<&str, bool> =
        shown.iter().enumerate().map(|(i, (path, _, _))| (*path, last_child[&parent(path)] == i)).collect();

    let mut out = format!("{root_name}/\n");
    for (path, is_dir, excluded) in &shown {
        for (slash, _) in path.match_indices('/') {
            out.push_str(if is_last[&path[..slash]] { "    " } else { "│   " });
        }
        out.push_str(if is_last[path] { "└── " } else { "├── " });
        out.push_str(path.rsplit('/').next().unwrap_or(path));
        if *is_dir {
            out.push('/');
        }
        if *excluded {
            out.push_str(" [excluded]");
        }
        out.push('\n');
    }
    out
}

pub fn write_header(out: &mut dyn Write, format: Format, tree: Option<&str>) -> io::Result<()> {
    match format {
        Format::Markdown => {
            out.write_all(b"# Codebase Snapshot\n\n")?;
            if let Some(t) = tree {
                let f = fence(t);
                write!(out, "## Structure\n\n{f}\n{t}{f}\n\n---\n\n")?;
            }
            out.write_all(b"## Files\n\n")
        }
        Format::Xml => {
            out.write_all(b"<snapshot>\n")?;
            match tree {
                Some(t) => writeln!(out, "<tree>{}</tree>", xml_escape(t, false)),
                None => Ok(()),
            }
        }
        Format::Text => match tree {
            Some(t) => writeln!(out, "{t}"),
            None => Ok(()),
        },
        Format::Json => write!(out, "{{\"tree\":{},\"files\":[", tree.map_or("null".to_string(), json)),
    }
}

/// Markdown placeholder after each file in git mode (v3.2 parity).
pub const WHAT_CHANGED: &str = "> **What changed:** <!-- describe the change -->\n\n";

/// Bytes between two file blocks.
pub fn separator(format: Format) -> &'static [u8] {
    if format == Format::Json { b"," } else { b"" }
}

/// `content` is transformed text ending in '\n' (or empty). Blocks are joined with `separator`.
pub fn write_file(out: &mut dyn Write, format: Format, path: &str, language: Option<&str>, content: &str) -> io::Result<()> {
    match format {
        Format::Markdown => {
            let f = fence(content);
            // A code span around a path that itself contains backticks needs a longer delimiter.
            let (open, close) = if path.contains('`') { ("`` ", " ``") } else { ("`", "`") };
            write!(out, "### {open}{path}{close}\n\n{f}{}\n{content}{f}\n\n", language.unwrap_or(""))
        }
        Format::Xml => {
            write!(out, "<file path=\"{}\"", xml_escape(path, true))?;
            if let Some(lang) = language {
                write!(out, " language=\"{lang}\"")?;
            }
            writeln!(out, ">{}</file>", xml_escape(content, false))
        }
        Format::Text => writeln!(out, "===== {path} =====\n{content}"),
        Format::Json => {
            let lang = language.map_or("null".to_string(), json);
            write!(out, "{{\"path\":{},\"language\":{lang},\"content\":{}}}", json(path), json(content))
        }
    }
}

pub fn write_footer(out: &mut dyn Write, format: Format) -> io::Result<()> {
    match format {
        Format::Xml => out.write_all(b"</snapshot>\n"),
        Format::Json => out.write_all(b"]}\n"),
        Format::Markdown | Format::Text => Ok(()),
    }
}

fn json(s: &str) -> String {
    serde_json::to_string(s).expect("a str always serialises")
}

/// Control characters other than tab/newline are not allowed in XML 1.0 and become U+FFFD.
fn xml_escape(s: &str, attribute: bool) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            '\t' | '\n' => out.push(c),
            '\u{fffe}' | '\u{ffff}' => out.push(char::REPLACEMENT_CHARACTER),
            c if (c as u32) < 0x20 => out.push(char::REPLACEMENT_CHARACTER),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Filters, Overrides, ScanOptions, scan, select};

    #[test]
    fn fence_longer_than_content() {
        assert_eq!(fence("a ``` b ```` c"), "`````");
        assert_eq!(fence("plain"), "```");
    }

    #[test]
    fn tree_marks_excluded_dirs() {
        let t = tempfile::tempdir().unwrap();
        for p in ["src/a.rs", "src/b.rs", "node_modules/x.js", "README.md"] {
            let p = t.path().join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "x").unwrap();
        }
        let s = scan(t.path(), &ScanOptions::default()).unwrap();
        let none = Overrides::new();
        let d = select(&s, &Filters::default(), &none).unwrap();
        assert_eq!(
            tree_text("proj", &d),
            "proj/\n├── README.md\n├── node_modules/ [excluded]\n└── src/\n    ├── a.rs\n    └── b.rs\n"
        );
    }

    #[test]
    fn xml_escapes() {
        let mut out = Vec::new();
        write_file(&mut out, Format::Xml, "a\"b.rs", Some("rust"), "a<b && c>\"d\"\u{c}\n").unwrap();
        let out = String::from_utf8(out).unwrap();
        assert!(out.contains("path=\"a&quot;b.rs\""), "{out}");
        assert!(out.contains("a&lt;b &amp;&amp; c&gt;\"d\"\u{fffd}"), "{out}");
    }

    #[test]
    fn json_is_valid() {
        let mut out = Vec::new();
        write_header(&mut out, Format::Json, Some("proj/\n")).unwrap();
        write_file(&mut out, Format::Json, "a.rs", Some("rust"), "fn a() {}\n").unwrap();
        out.extend_from_slice(separator(Format::Json));
        write_file(&mut out, Format::Json, "b.txt", None, "say \"hi\"\n\\path\n").unwrap();
        write_footer(&mut out, Format::Json).unwrap();
        let v: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(v["files"][1]["content"], "say \"hi\"\n\\path\n");
        assert_eq!(v["files"][1]["language"], serde_json::Value::Null);
    }
}
