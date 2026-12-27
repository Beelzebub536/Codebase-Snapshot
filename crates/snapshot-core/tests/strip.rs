mod common;

use common::{assert_golden, testdata};
use snapshot_core::strip::strip_comments;

const LANGUAGES: &[(&str, &str)] = &[
    ("python", "py"),
    ("javascript", "js"),
    ("typescript", "ts"),
    ("tsx", "tsx"),
    ("c", "c"),
    ("cpp", "cpp"),
    ("go", "go"),
    ("rust", "rs"),
    ("java", "java"),
    ("csharp", "cs"),
    ("css", "css"),
    ("html", "html"),
    ("bash", "sh"),
    ("ruby", "rb"),
    ("php", "php"),
    ("kotlin", "kt"),
    ("swift", "swift"),
];

#[test]
fn every_language_golden() {
    for (id, ext) in LANGUAGES {
        let input = std::fs::read_to_string(testdata(&format!("strip/{id}.{ext}"))).unwrap();
        let out = strip_comments(&input, id, false).unwrap_or_else(|e| panic!("{id}: {e}"));
        assert_eq!(out.lines().count(), input.lines().count(), "{id}: line count changed");
        assert_golden(&format!("strip/{id}.expected.{ext}"), &out);
    }
}

#[test]
fn python_docstrings() {
    let input = std::fs::read_to_string(testdata("strip/python_docstrings.py")).unwrap();
    let out = strip_comments(&input, "python", true).unwrap();
    assert!(out.contains(r#"x = """not a docstring""""#), "{out}");
    assert!(!out.contains("docstring."), "{out}");
    assert_golden("strip/python_docstrings.expected.py", &out);
}

#[test]
fn syntax_error_falls_back() {
    assert!(strip_comments("fn main( {", "rust", false).is_err());
}

#[test]
fn unknown_language_passes() {
    assert_eq!(strip_comments("// hi", "cobol", false), Ok("// hi".to_string()));
}

#[test]
fn shebang_kept() {
    assert_eq!(strip_comments("#!/bin/sh\n# c\necho hi\n", "bash", false), Ok("#!/bin/sh\n\necho hi\n".to_string()));
}

#[test]
fn inline_block_keeps_tokens_apart() {
    assert_eq!(strip_comments("int a/*x*/=1;", "c", false), Ok("int a =1;".to_string()));
}

#[test]
fn comment_text_inside_attribute_value_kept() {
    let src = "<p title=\"<!-- x -->\">Hi</p>\n";
    assert_eq!(strip_comments(src, "html", false), Ok(src.to_string()));
}

#[test]
fn docstring_that_is_the_whole_body_is_kept() {
    let src = "class E(Exception):\n    \"\"\"doc\"\"\"\n\nx = 1\n";
    assert_eq!(strip_comments(src, "python", true), Ok(src.to_string()));
    let src = "def f():\n    \"\"\"doc\"\"\"  # c\n";
    assert_eq!(strip_comments(src, "python", true), Ok("def f():\n    \"\"\"doc\"\"\"\n".to_string()));
}

#[test]
fn f_strings_and_bytes_are_not_docstrings() {
    let src = "def f():\n    f\"{x()}\"\n    b\"y\"\n    return 1\n";
    assert_eq!(strip_comments(src, "python", true), Ok(src.to_string()));
}

#[test]
fn comment_lookalike_in_a_ruby_heredoc_is_kept() {
    let src = "eval <<-EOM\n  warn \"from #\\{where}. Use #{x} instead\"\nEOM\n";
    assert_eq!(strip_comments(src, "ruby", false), Ok(src.to_string()));
}
