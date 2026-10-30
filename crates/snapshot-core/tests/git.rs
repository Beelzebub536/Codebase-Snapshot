mod common;

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use common::fixture;
use snapshot_core::git::{GitMode, changed_files};
use snapshot_core::{Filters, Overrides, Reason, ScanOptions, scan, select};

fn git_available() -> bool {
    Command::new("git").arg("--version").output().is_ok()
}

/// Runs git in `dir` isolated from the user's and system's config.
fn git(dir: &Path, args: &[&str]) {
    let empty = dir.join(".git-test-config");
    if !empty.exists() {
        std::fs::write(&empty, "").unwrap();
    }
    let out = Command::new("git")
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", &empty)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn set(paths: &[&str]) -> BTreeSet<String> {
    paths.iter().map(|p| p.to_string()).collect()
}

fn write(dir: &Path, path: &str, text: &str) {
    let p = dir.join(path);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// Repo whose test-config file is ignored, so it never shows up as untracked.
fn repo(files: &[(&str, &[u8])]) -> tempfile::TempDir {
    let t = fixture(files);
    git(t.path(), &["init", "-q"]);
    write(t.path(), ".git/info/exclude", ".git-test-config\n");
    t
}

#[test]
fn changed_staged_untracked() {
    if !git_available() {
        return eprintln!("git not installed; skipping");
    }
    let t = repo(&[("a.rs", b"a"), ("b.rs", b"b")]);
    let p = t.path();
    git(p, &["add", "-A"]);
    git(p, &["commit", "-qm", "c1"]);
    write(p, "a.rs", "a2");
    write(p, "c.rs", "c");
    git(p, &["add", "c.rs"]);
    write(p, "d.rs", "d");
    std::fs::remove_file(p.join("b.rs")).unwrap();
    assert_eq!(changed_files(p, &GitMode::Changed).unwrap(), set(&["a.rs", "c.rs", "d.rs"]));
    assert_eq!(changed_files(p, &GitMode::Staged).unwrap(), set(&["c.rs"]));
    assert_eq!(changed_files(p, &GitMode::Untracked).unwrap(), set(&["d.rs"]));
}

#[test]
fn since_ref() {
    if !git_available() {
        return;
    }
    let t = repo(&[("a.rs", b"a")]);
    let p = t.path();
    git(p, &["add", "-A"]);
    git(p, &["commit", "-qm", "c1"]);
    write(p, "b.rs", "b");
    git(p, &["add", "-A"]);
    git(p, &["commit", "-qm", "c2"]);
    assert_eq!(changed_files(p, &GitMode::Since("HEAD~1".into())).unwrap(), set(&["b.rs"]));
}

#[test]
fn repo_without_commits() {
    if !git_available() {
        return;
    }
    let t = repo(&[("a.rs", b"a")]);
    assert_eq!(changed_files(t.path(), &GitMode::Changed).unwrap(), set(&["a.rs"]));
}

#[test]
fn not_a_repo_is_clear_error() {
    if !git_available() {
        return;
    }
    let t = fixture(&[("a.rs", b"a")]);
    let e = changed_files(t.path(), &GitMode::Changed).unwrap_err();
    assert!(e.contains("is not inside a git repository"), "{e}");
}

#[test]
fn scan_root_below_repo_root() {
    if !git_available() {
        return;
    }
    let t = repo(&[("sub/x.rs", b"x"), ("y.rs", b"y")]);
    assert_eq!(changed_files(&t.path().join("sub"), &GitMode::Changed).unwrap(), set(&["x.rs"]));
}

#[test]
fn ref_cannot_inject_options() {
    if !git_available() {
        return;
    }
    let t = repo(&[("a.rs", b"a")]);
    let e = changed_files(t.path(), &GitMode::Since("--output=pwned".into())).unwrap_err();
    assert!(e.contains("--output=pwned"), "{e}");
    assert!(!t.path().join("pwned").exists());
}

#[test]
fn paths_with_shell_characters() {
    if !git_available() {
        return;
    }
    let name = "a;b&$(x)'q.rs";
    let t = repo(&[(name, b"a")]);
    assert_eq!(changed_files(t.path(), &GitMode::Untracked).unwrap(), set(&[name]));
}

#[test]
fn only_filter_in_select() {
    let t = fixture(&[("a.rs", b""), ("b.rs", b"")]);
    let s = scan(t.path(), &ScanOptions::default()).unwrap();
    let none = Overrides::new();
    let f = Filters { only: Some(set(&["a.rs"])), ..Filters::default() };
    let d = select(&s, &f, &none).unwrap();
    let b = d.iter().find(|d| d.entry.path == "b.rs").unwrap();
    assert_eq!(b.rule, Some(Reason::NotChanged));
    assert!(d.iter().find(|d| d.entry.path == "a.rs").unwrap().included);
}
