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

    let mut repo_paths = BTreeSet::new();
    let status = git(root, &["status", "--porcelain=v1", "-z", "--untracked-files=all"])?;
    let mut fields = status.split(|&b| b == 0).filter(|f| f.len() > 3);
    while let Some(f) = fields.next() {
        let (x, y) = (f[0], f[1]);
        if x == b'R' || x == b'C' {
            fields.next(); // a rename or copy is followed by its old path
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
        let diff = git(root, &["diff", "--name-only", "-z", "--diff-filter=d", r, "--"])?;
        repo_paths.extend(diff.split(|&b| b == 0).filter(|f| !f.is_empty()).map(|f| String::from_utf8_lossy(f).into_owned()));
    }
    Ok(repo_paths.into_iter().filter_map(|p| p.strip_prefix(&prefix).map(str::to_string)).collect())
}

fn git(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = Command::new("git").current_dir(root).args(args).output().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "git is not installed or not on PATH".to_string(),
        _ => format!("could not run git: {e}"),
    })?;
    if out.status.success() {
        return Ok(out.stdout);
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    if stderr.contains("not a git repository") {
        return Err(format!("{} is not inside a git repository", root.display()));
    }
    Err(format!("git {}: {}", args.join(" "), stderr.lines().next().unwrap_or("failed")))
}
