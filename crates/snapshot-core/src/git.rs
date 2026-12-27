//! Files git reports as changed. Git runs with argument arrays only: refs are validated, never a shell string.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitMode {
    /// Staged, unstaged and untracked.
    Changed,
    Staged,
    Untracked,
    /// Changed since a ref (commit, branch, tag), plus untracked files.
    Since(String),
}

/// Scan-root-relative '/' paths of files git reports for `mode`. Deleted files are left out (no content).
pub fn changed_files(root: &Path, mode: &GitMode) -> Result<BTreeSet<String>, String> {
    if let GitMode::Since(r) = mode
        && (r.is_empty() || r.starts_with('-'))
    {
        return Err(format!("invalid git ref `{r}`"));
    }
    // Git prints repo-relative paths; the scan root may be a subfolder of the repo.
    let prefix = String::from_utf8_lossy(&git(root, &["rev-parse", "--show-prefix"])?).trim().to_string();

    let safe = no_repo_commands(root)?;
    let with = |args: &[&'static str]| -> Vec<String> { safe.iter().cloned().chain(args.iter().map(|a| a.to_string())).collect() };

    let mut repo_paths = BTreeSet::new();
    let status = git(root, &with(&["status", "--porcelain=v1", "-z", "--untracked-files=all"]))?;
    let mut fields = status.split(|&b| b == 0);
    while let Some(f) = fields.next() {
        if f.len() < 4 {
            continue; // the empty field after the last NUL
        }
        let (x, y) = (f[0], f[1]);
        if [x, y].iter().any(|c| matches!(c, b'R' | b'C')) {
            fields.next(); // a rename or copy (staged or in the worktree) is followed by its old path
        }
        let keep = match mode {
            GitMode::Changed => x != b'D' && y != b'D',
            GitMode::Staged => !matches!(x, b' ' | b'?' | b'D'),
            GitMode::Untracked | GitMode::Since(_) => x == b'?',
        };
        if keep {
            repo_paths.insert(String::from_utf8_lossy(&f[3..]).into_owned());
        }
    }
    if let GitMode::Since(r) = mode {
        let mut args = with(&["diff", "--name-only", "-z", "--diff-filter=d", "--no-relative", "--no-ext-diff", "--no-textconv"]);
        args.extend([r.clone(), "--".to_string()]);
        let diff = git(root, &args)?;
        repo_paths.extend(diff.split(|&b| b == 0).filter(|f| !f.is_empty()).map(|f| String::from_utf8_lossy(f).into_owned()));
    }
    Ok(repo_paths.into_iter().filter_map(|p| p.strip_prefix(&prefix).map(str::to_string)).collect())
}

/// `-c` settings that stop a repository's own config from running commands during status/diff:
/// fsmonitor hooks and clean/smudge/process filter drivers. Reading config runs nothing.
fn no_repo_commands(root: &Path) -> Result<Vec<String>, String> {
    let mut args = vec!["-c".to_string(), "core.fsmonitor=false".to_string()];
    // -z: "key\nvalue\0"; subsection names may contain spaces and dots.
    let listed = run(root, &["config", "-z", "--get-regexp", r"^filter\..*\.(clean|smudge|process|required)$"])?;
    let mut drivers = BTreeSet::new();
    for entry in listed.stdout.split(|&b| b == 0).filter(|e| !e.is_empty()) {
        let key = String::from_utf8_lossy(entry.split(|&b| b == b'\n').next().unwrap_or_default()).into_owned();
        if let Some(name) = key.strip_prefix("filter.").and_then(|k| k.rsplit_once('.')).map(|(name, _)| name.to_string()) {
            drivers.insert(name);
        }
    }
    for name in drivers {
        for setting in ["clean=", "smudge=", "process=", "required=false"] {
            args.extend(["-c".to_string(), format!("filter.{name}.{setting}")]);
        }
    }
    Ok(args)
}

fn git<S: AsRef<std::ffi::OsStr>>(root: &Path, args: &[S]) -> Result<Vec<u8>, String> {
    let out = run(root, args)?;
    if out.status.success() {
        return Ok(out.stdout);
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    if stderr.contains("not a git repository") {
        return Err(format!("{} is not inside a git repository", root.display()));
    }
    let shown: Vec<String> = args.iter().map(|a| a.as_ref().to_string_lossy().into_owned()).collect();
    let start = shown.chunks(2).take_while(|pair| pair[0] == "-c").count() * 2; // our own safety settings are noise
    Err(format!("git {}: {}", shown[start..].join(" "), stderr.lines().next().unwrap_or("failed")))
}

/// Runs git with an argument array (never a shell). Any exit status is returned.
fn run<S: AsRef<std::ffi::OsStr>>(root: &Path, args: &[S]) -> Result<std::process::Output, String> {
    Command::new("git").current_dir(root).args(args).output().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "git is not installed or not on PATH".to_string(),
        _ => format!("could not run git: {e}"),
    })
}
