//! Effective selection = rules applied to scan facts, then user overrides.
//! Computed fresh on every call and nothing is stored, so a toggled filter can never get stuck.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};

use crate::{Entry, Reason, Scan};

#[derive(Debug, Clone)]
pub struct Filters {
    /// Bytes; a file of exactly this size is included.
    pub max_size: Option<u64>,
    /// Without the dot, matched case-insensitively.
    pub disabled_extensions: BTreeSet<String>,
    pub include_globs: Vec<String>,
    pub exclude_globs: Vec<String>,
    /// Git mode: only these paths. `None` = no git filter.
    pub only: Option<BTreeSet<String>>,
}

impl Default for Filters {
    fn default() -> Self {
        Filters {
            max_size: Some(200 * 1024),
            disabled_extensions: BTreeSet::new(),
            include_globs: Vec::new(),
            exclude_globs: Vec::new(),
            only: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Override {
    Include,
    Exclude,
}

/// Key: relative path of a file or folder, no trailing '/'. The nearest key on the path wins.
/// Exclude covers everything below it; include on a folder only cancels an exclude above it.
pub type Overrides = BTreeMap<String, Override>;

#[derive(Debug)]
pub struct Decision<'a> {
    pub entry: &'a Entry,
    pub included: bool,
    /// What the rules alone decided; `None` = the rules include it.
    pub rule: Option<Reason>,
    /// The override key that decided `included`, if any.
    pub overridden_by: Option<&'a str>,
}

/// Exclusions that are facts about the file, not preferences: no override can include it.
fn is_fact(rule: &Option<Reason>) -> bool {
    matches!(rule, Some(Reason::Binary | Reason::Symlink | Reason::Special | Reason::Unreadable))
}

impl Decision<'_> {
    /// True when no user choice can include this entry (binary, symlink, special file, unreadable).
    pub fn locked(&self) -> bool {
        is_fact(&self.rule)
    }

    /// Why it is in or out, for people: the rule, the override, or "" when the rules include it.
    pub fn why(&self) -> String {
        match (self.overridden_by, &self.rule) {
            (Some(key), Some(rule)) => format!("user override on {key} (rule: {rule})"),
            (Some(key), None) => format!("user override on {key}"),
            (None, Some(rule)) => rule.to_string(),
            (None, None) => String::new(),
        }
    }
}

/// One decision per scan entry, in scan order. Errors only on an invalid glob.
pub fn select<'a>(scan: &'a Scan, filters: &Filters, overrides: &'a Overrides) -> Result<Vec<Decision<'a>>, globset::Error> {
    let include = glob_set(&filters.include_globs)?;
    let exclude = glob_set(&filters.exclude_globs)?;
    Ok(scan
        .entries
        .iter()
        .map(|entry| {
            let rule =
                if entry.is_dir { entry.excluded.clone() } else { file_rule(entry, filters, &include, &exclude) };
            // An include on an ancestor folder only cancels excludes above it: the rules stay in charge inside,
            // so checking a folder never pulls in ignored, binary or secret files. An exact include beats the rule.
            let over = find_override(&entry.path, overrides)
                .filter(|(key, o)| **o == Override::Exclude || key.as_str() == entry.path)
                .filter(|_| !is_fact(&rule));
            Decision {
                entry,
                included: over.map_or(rule.is_none(), |(_, o)| *o == Override::Include),
                rule,
                overridden_by: over.map(|(k, _)| k.as_str()),
            }
        })
        .collect())
}

/// Decision for `path`, or for its nearest excluded ancestor folder if `path` is inside a pruned folder.
pub fn explain<'a, 'b>(decisions: &'b [Decision<'a>], path: &str) -> Option<&'b Decision<'a>> {
    let path = path.replace('\\', "/");
    let path = path.trim_end_matches('/');
    decisions.iter().find(|d| d.entry.path == path).or_else(|| {
        decisions.iter().find(|d| {
            d.entry.excluded.is_some() && path.strip_prefix(d.entry.path.as_str()).is_some_and(|rest| rest.starts_with('/'))
        })
    })
}

/// `path` relative to `root` ('/'-separated) if it lies inside it. Compares canonical paths, so letter case
/// (Windows) and `..` segments (Unix) cannot hide the output file from its own input.
pub fn relative_to(root: &std::path::Path, path: &std::path::Path) -> Option<String> {
    let root = std::fs::canonicalize(root).ok()?;
    let path = std::fs::canonicalize(path).ok().or_else(|| {
        let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(std::path::Path::new("."));
        Some(std::fs::canonicalize(parent).ok()?.join(path.file_name()?))
    })?;
    Some(path.strip_prefix(root).ok()?.to_string_lossy().replace('\\', "/"))
}

fn file_rule(e: &Entry, f: &Filters, include: &GlobSet, exclude: &GlobSet) -> Option<Reason> {
    if e.excluded.is_some() {
        return e.excluded.clone();
    }
    if e.binary {
        return Some(Reason::Binary);
    }
    if let Some(limit) = f.max_size.filter(|&limit| e.size > limit) {
        return Some(Reason::TooLarge { size: e.size, limit });
    }
    if let Some(ext) = Path::new(&e.path).extension().map(|x| x.to_string_lossy().to_ascii_lowercase())
        && f.disabled_extensions.iter().any(|d| d.eq_ignore_ascii_case(&ext))
    {
        return Some(Reason::Extension { ext });
    }
    if let Some(&i) = exclude.matches(&e.path).first() {
        return Some(Reason::ExcludeGlob { pattern: f.exclude_globs[i / 2].clone() });
    }
    if !f.include_globs.is_empty() && !include.is_match(&e.path) {
        return Some(Reason::NotInIncludeGlobs);
    }
    if f.only.as_ref().is_some_and(|only| !only.contains(&e.path)) {
        return Some(Reason::NotChanged);
    }
    None
}

fn find_override<'a>(path: &str, overrides: &'a Overrides) -> Option<(&'a String, &'a Override)> {
    let mut p = path;
    loop {
        if let Some(kv) = overrides.get_key_value(p) {
            return Some(kv);
        }
        p = &p[..p.rfind('/')?];
    }
}

/// Like gitignore: a pattern without '/' matches at any depth, a leading '/' or "./" means the root, and a folder
/// covers everything in it. Two globs per pattern, so match index / 2 is the pattern's index.
fn glob_set(patterns: &[String]) -> Result<GlobSet, globset::Error> {
    let mut b = GlobSetBuilder::new();
    for p in patterns {
        let glob = p.trim_end_matches('/');
        let glob = match glob.strip_prefix("./").or_else(|| glob.strip_prefix('/')) {
            Some(anchored) => anchored.to_string(),
            None if glob.contains('/') => glob.to_string(),
            None => format!("**/{glob}"),
        };
        for g in [&glob, &format!("{glob}/**")] {
            b.add(GlobBuilder::new(g).case_insensitive(cfg!(windows)).literal_separator(true).build()?);
        }
    }
    b.build()
}
