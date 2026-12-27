//! Which paths the ignore files and built-in defaults exclude, with git precedence.

use std::path::{Path, PathBuf};

use ignore::Match;
use ignore::gitignore::{Gitignore, GitignoreBuilder, gitconfig_excludes_path};

use crate::{Reason, Warning};

const SNAPSHOT_IGNORE: &str = ".snapshotignore";
const GIT_IGNORE: &str = ".gitignore";

/// Ignore files of the folders on the path from the root to the entry being checked.
pub(crate) struct IgnoreStack {
    root: PathBuf,
    defaults: Gitignore,
    never: Gitignore,
    levels: Vec<Level>,
}

struct Level {
    depth: usize,
    snapshot: Option<Gitignore>,
    git: Option<Gitignore>,
}

impl IgnoreStack {
    pub fn new(root: &Path, defaults: &str, warnings: &mut Vec<Warning>) -> Self {
        let mut b = builder(root);
        for line in defaults.lines() {
            if let Err(e) = b.add_line(None, line) {
                warnings.push(Warning { path: "(default ignores)".into(), message: e.to_string() });
            }
        }
        let defaults = b.build().unwrap_or_else(|e| {
            warnings.push(Warning { path: "(default ignores)".into(), message: e.to_string() });
            Gitignore::empty()
        });
        IgnoreStack { root: root.to_path_buf(), defaults, never: never(root), levels: Vec::new() }
    }

    /// On the built-in secrets list: checked before every other rule and cannot be overridden.
    pub fn never(&self, abs: &Path, is_dir: bool) -> bool {
        self.never.matched(abs, is_dir).is_ignore()
    }

    /// Rules from outside the scan root that git also applies: the user's global ignore file and, when `root` is a
    /// subfolder of a repository, the ignore files of the folders above it.
    pub fn push_parents(&mut self, root: &Path, warnings: &mut Vec<Warning>) {
        let Some(repo) = root.ancestors().find(|a| a.join(".git").exists()) else { return };
        if let Some(git) = gitconfig_excludes_path().and_then(|p| self.load(repo, &p, warnings)) {
            self.levels.push(Level { depth: 0, snapshot: None, git: Some(git) });
        }
        let mut above: Vec<&Path> = root.ancestors().skip(1).take_while(|a| a.starts_with(repo)).collect();
        above.reverse();
        for dir in above {
            self.push_dir(dir, 0, warnings);
        }
    }

    /// Load `.snapshotignore`, `.gitignore` and a repository's `info/exclude` from `dir` (absolute) as level `depth`.
    pub fn push_dir(&mut self, dir: &Path, depth: usize, warnings: &mut Vec<Warning>) {
        if let Some(git) = git_dir(dir).and_then(|g| self.load(dir, &g.join("info/exclude"), warnings)) {
            self.levels.push(Level { depth, snapshot: None, git: Some(git) });
        }
        let snapshot = self.load(dir, &dir.join(SNAPSHOT_IGNORE), warnings);
        let git = self.load(dir, &dir.join(GIT_IGNORE), warnings);
        if snapshot.is_some() || git.is_some() {
            self.levels.push(Level { depth, snapshot, git });
        }
    }

    /// Drop levels for folders at depth >= `depth` (we left them).
    pub fn truncate(&mut self, depth: usize) {
        self.levels.retain(|l| l.depth < depth);
    }

    /// `None` = not ignored. `.snapshotignore` files (deepest first), then `.gitignore` files, then defaults.
    pub fn check(&self, abs: &Path, is_dir: bool) -> Option<Reason> {
        let files = self.levels.iter().rev().flat_map(|l| &l.snapshot);
        let files = files.chain(self.levels.iter().rev().flat_map(|l| &l.git));
        // An ignore file only governs paths below its own folder.
        for gi in files.chain([&self.defaults]).filter(|gi| abs.starts_with(gi.path())) {
            match gi.matched(abs, is_dir) {
                Match::None => continue,
                Match::Whitelist(_) => return None,
                Match::Ignore(glob) => {
                    let pattern = glob.original().to_string();
                    return Some(match glob.from() {
                        Some(file) => Reason::IgnoreFile { file: rel_path(&self.root, file), pattern },
                        None => Reason::DefaultIgnore { pattern },
                    });
                }
            }
        }
        None
    }

    /// The patterns in the file `path`, applied relative to `dir`.
    fn load(&self, dir: &Path, path: &Path, warnings: &mut Vec<Warning>) -> Option<Gitignore> {
        if !path.is_file() {
            return None; // absent, or a pipe that would block the read
        }
        let Ok(bytes) = std::fs::read(path) else { return None };
        let mut b = builder(dir);
        // Line by line, lossily: one bad line (invalid glob or non-UTF-8 byte) must not drop the rest.
        let text = String::from_utf8_lossy(&bytes);
        for (i, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
            if let Err(e) = b.add_line(Some(path.to_path_buf()), line) {
                warnings.push(Warning { path: rel_path(&self.root, path), message: format!("line {}: {e}", i + 1) });
            }
        }
        match b.build() {
            Ok(gi) => Some(gi),
            Err(e) => {
                warnings.push(Warning { path: rel_path(&self.root, path), message: e.to_string() });
                None
            }
        }
    }
}

/// The folder holding `info/exclude` for the repository at `dir`. In a worktree or submodule `.git` is a file.
fn git_dir(dir: &Path) -> Option<PathBuf> {
    let git = dir.join(".git");
    if !git.is_file() {
        return git.is_dir().then_some(git);
    }
    let own = dir.join(std::fs::read_to_string(&git).ok()?.strip_prefix("gitdir:")?.trim());
    match std::fs::read_to_string(own.join("commondir")) {
        Ok(common) => Some(own.join(common.trim())), // worktrees share the main repository's file
        Err(_) => Some(own),
    }
}

fn never(root: &Path) -> Gitignore {
    let mut b = builder(root);
    for line in crate::defaults::NEVER.lines() {
        b.add_line(None, line).expect("built-in NEVER patterns are valid");
    }
    b.build().expect("built-in NEVER patterns are valid")
}

/// Why `path` (relative to the scan root) has no entry in the scan.
pub fn why_not_scanned(path: &str) -> String {
    let rel = path.replace('\\', "/");
    if never(Path::new("")).matched_path_or_any_parents(rel.trim_matches('/'), false).is_ignore() {
        format!("{path} is never included: it looks like a secret (.env file, key or credentials)")
    } else {
        format!("{path} is not in the scan")
    }
}

fn builder(root: &Path) -> GitignoreBuilder {
    let mut b = GitignoreBuilder::new(root);
    b.case_insensitive(cfg!(windows)).expect("case_insensitive never fails");
    b
}

/// `path` relative to `root`, '/'-separated.
pub(crate) fn rel_path(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    rel.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// Builds a temp tree; entries ending in '/' are folders.
    fn tree(entries: &[(&str, &[u8])]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (path, contents) in entries {
            let p = dir.path().join(path);
            if path.ends_with('/') {
                fs::create_dir_all(&p).unwrap();
            } else {
                fs::create_dir_all(p.parent().unwrap()).unwrap();
                fs::write(&p, contents).unwrap();
            }
        }
        dir
    }

    /// Stack with root (and `src` when present) pushed, no defaults.
    fn stack(root: &Path, defaults: &str) -> (IgnoreStack, Vec<Warning>) {
        let mut w = Vec::new();
        let mut s = IgnoreStack::new(root, defaults, &mut w);
        s.push_dir(root, 0, &mut w);
        if root.join("src").is_dir() {
            s.push_dir(&root.join("src"), 1, &mut w);
        }
        (s, w)
    }

    #[test]
    fn nested_gitignore_applies_below_its_folder() {
        let t = tree(&[("src/.gitignore", b"*.tmp"), ("src/a.tmp", b""), ("a.tmp", b"")]);
        let (s, _) = stack(t.path(), "");
        assert_eq!(
            s.check(&t.path().join("src/a.tmp"), false),
            Some(Reason::IgnoreFile { file: "src/.gitignore".into(), pattern: "*.tmp".into() })
        );
        assert_eq!(s.check(&t.path().join("a.tmp"), false), None);
    }

    #[test]
    fn deeper_negation_beats_shallower_ignore() {
        let t = tree(&[(".gitignore", b"*.log"), ("src/.gitignore", b"!keep.log"), ("src/keep.log", b"")]);
        let (s, _) = stack(t.path(), "");
        assert_eq!(s.check(&t.path().join("src/keep.log"), false), None);
        assert!(s.check(&t.path().join("src/other.log"), false).is_some());
    }

    #[test]
    fn snapshotignore_beats_gitignore() {
        let t = tree(&[(".gitignore", b"!x.txt"), (".snapshotignore", b"x.txt"), ("x.txt", b"")]);
        let (s, _) = stack(t.path(), "");
        assert_eq!(
            s.check(&t.path().join("x.txt"), false),
            Some(Reason::IgnoreFile { file: ".snapshotignore".into(), pattern: "x.txt".into() })
        );
    }

    #[test]
    fn dir_only_and_anchored_patterns() {
        let t = tree(&[(".gitignore", b"build/\n/root.txt"), ("sub/", b"")]);
        let (s, _) = stack(t.path(), "");
        assert!(s.check(&t.path().join("build"), true).is_some());
        assert_eq!(s.check(&t.path().join("build"), false), None);
        assert!(s.check(&t.path().join("root.txt"), false).is_some());
        assert_eq!(s.check(&t.path().join("sub/root.txt"), false), None);
    }

    #[test]
    fn double_star() {
        let t = tree(&[(".gitignore", b"a/**/z.txt")]);
        let (s, _) = stack(t.path(), "");
        assert!(s.check(&t.path().join("a/b/c/z.txt"), false).is_some());
        assert_eq!(s.check(&t.path().join("b/z.txt"), false), None);
    }

    #[test]
    fn defaults_are_lowest() {
        let t = tree(&[("x", b"")]);
        let (s, _) = stack(t.path(), crate::defaults::DEFAULT_IGNORES);
        assert_eq!(s.check(&t.path().join("a.log"), false), Some(Reason::DefaultIgnore { pattern: "*.log".into() }));
        assert!(s.check(&t.path().join("web/node_modules"), true).is_some());

        let t = tree(&[(".gitignore", b"!a.log")]);
        let (s, _) = stack(t.path(), crate::defaults::DEFAULT_IGNORES);
        assert_eq!(s.check(&t.path().join("a.log"), false), None);
    }

    #[test]
    fn crlf_and_bad_lines() {
        let t = tree(&[(".gitignore", b"*.log  \r\n[z-a]\r\n")]);
        let (s, w) = stack(t.path(), "");
        assert!(s.check(&t.path().join("x.log"), false).is_some());
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].path, ".gitignore");
    }

    #[test]
    fn truncate_forgets_left_folders() {
        let t = tree(&[("src/.gitignore", b"*.tmp")]);
        let (mut s, _) = stack(t.path(), "");
        s.truncate(1);
        assert_eq!(s.check(&t.path().join("src/b.tmp"), false), None);
    }
}
