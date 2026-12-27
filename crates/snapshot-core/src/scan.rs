//! Walk the project once and record facts per entry. Excluded folders are not entered.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use rayon::prelude::*;
use walkdir::WalkDir;

use crate::classify::{is_binary, language_for};
use crate::defaults::DEFAULT_IGNORES;
use crate::ignore_rules::{IgnoreStack, rel_path};
use crate::{Reason, Warning};

const SNIFF_BYTES: u64 = 8000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanOptions {
    /// Read `.gitignore` and `.snapshotignore` files.
    pub use_ignore_files: bool,
    pub include_hidden: bool,
    /// Gitignore syntax; empty for none.
    pub default_ignores: String,
}

impl Default for ScanOptions {
    fn default() -> Self {
        ScanOptions { use_ignore_files: true, include_hidden: true, default_ignores: DEFAULT_IGNORES.to_string() }
    }
}

#[derive(Debug, Clone)]
pub struct Entry {
    /// Relative to the scan root, '/'-separated.
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub binary: bool,
    pub language: Option<&'static str>,
    /// Only scan-time reasons: DefaultIgnore, IgnoreFile, Hidden, Symlink, Special, Unreadable.
    pub excluded: Option<Reason>,
}

#[derive(Debug)]
pub struct Scan {
    pub root: PathBuf,
    pub entries: Vec<Entry>,
    pub warnings: Vec<Warning>,
}

/// Errors only when `root` is not a readable folder; everything below it becomes entries or warnings.
pub fn scan(root: &Path, opts: &ScanOptions) -> io::Result<Scan> {
    // Ignore matchers drop a leading "./" from their root while walked paths keep it; absolute paths agree.
    let root = &std::path::absolute(root)?;
    let meta = root.metadata().map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", root.display())))?;
    if !meta.is_dir() {
        return Err(io::Error::new(io::ErrorKind::NotADirectory, format!("{} is not a folder", root.display())));
    }
    let mut warnings = Vec::new();
    let mut stack = IgnoreStack::new(root, &opts.default_ignores, &mut warnings);
    if opts.use_ignore_files {
        stack.push_parents(root, &mut warnings);
        stack.push_dir(root, 0, &mut warnings);
    }

    let mut entries = Vec::new();
    // Sequential walk: keeps output order and pruning simple. Only the content sniff below is parallel.
    let mut it = WalkDir::new(root).min_depth(1).sort_by_file_name().into_iter();
    while let Some(next) = it.next() {
        let e = match next {
            Ok(e) => e,
            Err(err) => {
                let path = err.path().map(|p| rel_path(root, p)).unwrap_or_default();
                // A folder we listed but cannot open: say so in its entry, not only in a warning.
                if let Some(dir) = entries.iter_mut().rev().find(|e: &&mut Entry| e.is_dir && e.path == path) {
                    dir.excluded = Some(Reason::Unreadable);
                }
                warnings.push(Warning { path, message: err.to_string() });
                continue;
            }
        };
        stack.truncate(e.depth());
        let is_dir = e.file_type().is_dir();
        // Secrets are left out of the scan itself, so nothing downstream can show or pick them.
        if stack.never(e.path(), is_dir) {
            if is_dir {
                it.skip_current_dir();
            }
            continue;
        }
        let excluded = if e.path_is_symlink() {
            Some(Reason::Symlink)
        } else if !is_dir && !e.file_type().is_file() {
            Some(Reason::Special)
        } else if !opts.include_hidden && e.file_name().to_string_lossy().starts_with('.') {
            Some(Reason::Hidden)
        } else {
            stack.check(e.path(), is_dir)
        };
        if is_dir {
            if excluded.is_some() {
                it.skip_current_dir();
            } else if opts.use_ignore_files {
                stack.push_dir(e.path(), e.depth(), &mut warnings);
            }
        }
        let path = rel_path(root, e.path());
        entries.push(Entry {
            language: if is_dir { None } else { language_for(&path) },
            size: if is_dir { 0 } else { e.metadata().map(|m| m.len()).unwrap_or(0) },
            path,
            is_dir,
            binary: false,
            excluded,
        });
    }

    let sniff_warnings: Vec<Warning> = entries
        .par_iter_mut()
        .filter(|e| !e.is_dir && e.excluded.is_none())
        .filter_map(|e| match sniff(&root.join(&e.path)) {
            Ok(binary) => {
                e.binary = binary;
                None
            }
            Err(err) => {
                e.excluded = Some(Reason::Unreadable);
                Some(Warning { path: e.path.clone(), message: err.to_string() })
            }
        })
        .collect();
    warnings.extend(sniff_warnings);

    Ok(Scan { root: root.to_path_buf(), entries, warnings })
}

fn sniff(path: &Path) -> io::Result<bool> {
    let mut head = Vec::with_capacity(SNIFF_BYTES as usize);
    File::open(path)?.take(SNIFF_BYTES).read_to_end(&mut head)?;
    Ok(is_binary(&head))
}
