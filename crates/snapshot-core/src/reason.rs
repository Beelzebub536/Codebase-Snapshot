//! Why an entry is excluded, and non-fatal problems met along the way. Shared by every stage and front end.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    DefaultIgnore { pattern: String },
    /// `file` is the ignore file's path relative to the scan root, e.g. "src/.gitignore".
    IgnoreFile { file: String, pattern: String },
    Hidden,
    Symlink,
    /// Named pipe, socket or device: reading one can block forever.
    Special,
    Unreadable,
    Binary,
    TooLarge { size: u64, limit: u64 },
    Extension { ext: String },
    ExcludeGlob { pattern: String },
    NotInIncludeGlobs,
    NotChanged,
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Reason::DefaultIgnore { pattern } => write!(f, "default ignore (`{pattern}`)"),
            Reason::IgnoreFile { file, pattern } => write!(f, "ignored by {file} (`{pattern}`)"),
            Reason::Hidden => f.write_str("hidden"),
            Reason::Symlink => f.write_str("symlink"),
            Reason::Special => f.write_str("not a regular file"),
            Reason::Unreadable => f.write_str("unreadable"),
            Reason::Binary => f.write_str("binary"),
            Reason::TooLarge { size, limit } => write!(f, "too large ({size} > {limit} bytes)"),
            Reason::Extension { ext } => write!(f, "extension .{ext} is off"),
            Reason::ExcludeGlob { pattern } => write!(f, "excluded by --exclude (`{pattern}`)"),
            Reason::NotInIncludeGlobs => f.write_str("not matched by any --include"),
            Reason::NotChanged => f.write_str("not changed in git"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Warning {
    pub path: String,
    pub message: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reason_display() {
        let r = Reason::IgnoreFile { file: "src/.gitignore".into(), pattern: "*.log".into() };
        assert_eq!(r.to_string(), "ignored by src/.gitignore (`*.log`)");
        let r = Reason::TooLarge { size: 300_000, limit: 204_800 };
        assert_eq!(r.to_string(), "too large (300000 > 204800 bytes)");
        let r = Reason::DefaultIgnore { pattern: "node_modules/".into() };
        assert_eq!(r.to_string(), "default ignore (`node_modules/`)");
    }
}
