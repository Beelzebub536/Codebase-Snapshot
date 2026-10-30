//! File facts that need no configuration: binary or text, and which language.

/// `head` is at most the first 8000 bytes (git's heuristic). UTF-16 text contains NULs, so a BOM wins.
pub fn is_binary(head: &[u8]) -> bool {
    if head.starts_with(&[0xFF, 0xFE]) || head.starts_with(&[0xFE, 0xFF]) {
        return false;
    }
    head.contains(&0)
}

/// Language id (the tree-sitter grammar name) from the file extension.
pub fn language_for(path: &str) -> Option<&'static str> {
    let name = path.rsplit('/').next()?;
    let (_, ext) = name.rsplit_once('.')?;
    Some(match ext.to_ascii_lowercase().as_str() {
        "py" => "python",
        "js" | "mjs" | "cjs" | "jsx" => "javascript",
        "ts" | "mts" | "cts" => "typescript",
        "tsx" => "tsx",
        "c" => "c",
        "h" | "cpp" | "cc" | "cxx" | "hpp" | "hh" | "hxx" => "cpp",
        "go" => "go",
        "rs" => "rust",
        "java" => "java",
        "cs" => "csharp",
        "css" => "css",
        "html" | "htm" => "html",
        "sh" | "bash" => "bash",
        "rb" => "ruby",
        "php" => "php",
        "kt" | "kts" => "kotlin",
        "swift" => "swift",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nul_byte_is_binary() {
        assert!(is_binary(b"PNG\x00\x01"));
    }

    #[test]
    fn plain_text_is_not_binary() {
        assert!(!is_binary(b"fn main() {}\n"));
    }

    #[test]
    fn empty_is_not_binary() {
        assert!(!is_binary(b""));
    }

    #[test]
    fn utf16_with_bom_is_text() {
        assert!(!is_binary(b"\xFF\xFEa\x00b\x00"));
        assert!(!is_binary(b"\xFE\xFF\x00a"));
    }

    #[test]
    fn languages() {
        assert_eq!(language_for("src/a.test.js"), Some("javascript"));
        assert_eq!(language_for("X.TSX"), Some("tsx"));
        assert_eq!(language_for("lib.h"), Some("cpp"));
        assert_eq!(language_for("Makefile"), None);
        assert_eq!(language_for("notes.txt"), None);
    }
}
