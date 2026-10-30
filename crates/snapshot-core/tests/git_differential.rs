//! Our ignore decisions must equal git's own (`git check-ignore`) on this fixture.

mod common;

use std::process::Command;

use common::fixture;
use snapshot_core::{ScanOptions, scan};

const ROOT_IGNORE: &[u8] = b"# a comment
*.log
build/
/root.txt
a/**/z.txt
\\#hash.txt
";

#[test]
fn matches_git_check_ignore() {
    if Command::new("git").arg("--version").output().is_err() {
        eprintln!("git not installed; skipping");
        return;
    }
    let t = fixture(&[
        (".gitignore", ROOT_IGNORE),
        ("src/.gitignore", b"!keep.log\n*.tmp\n"),
        ("a.log", b""),
        ("src/keep.log", b""),
        ("src/x.log", b""),
        ("src/y.tmp", b""),
        ("y.tmp", b""),
        ("build/out.o", b""),
        ("src/build", b""),
        ("root.txt", b""),
        ("sub/root.txt", b""),
        ("a/b/c/z.txt", b""),
        ("b/z.txt", b""),
        ("#hash.txt", b""),
        ("hash.txt", b""),
        ("main.rs", b""),
    ]);
    let empty_config = t.path().join("empty.gitconfig");
    std::fs::write(&empty_config, b"").unwrap();
    let git = |args: &[&str]| {
        Command::new("git")
            .current_dir(t.path())
            .env("GIT_CONFIG_GLOBAL", &empty_config)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .args(args)
            .output()
            .unwrap()
    };
    assert!(git(&["init", "-q"]).status.success());

    let opts = ScanOptions { use_ignore_files: true, include_hidden: true, default_ignores: ".git/\nempty.gitconfig\n".into() };
    let s = scan(t.path(), &opts).unwrap();
    let mut mismatches = Vec::new();
    for e in s.entries.iter().filter(|e| e.path != ".git" && e.path != "empty.gitconfig") {
        let path = if e.is_dir { format!("{}/", e.path) } else { e.path.clone() };
        let out = git(&["check-ignore", "-q", "--no-index", "--", &path]);
        let git_ignored = match out.status.code() {
            Some(0) => true,
            Some(1) => false,
            _ => panic!("git check-ignore failed on {path}: {}", String::from_utf8_lossy(&out.stderr)),
        };
        if e.excluded.is_some() != git_ignored {
            mismatches.push(format!("{path}: ours={:?} git_ignored={git_ignored}", e.excluded));
        }
    }
    assert!(mismatches.is_empty(), "differences from git:\n{}", mismatches.join("\n"));
    // Guard against a vacuous pass: the fixture must exercise both outcomes.
    assert!(s.entries.iter().any(|e| e.excluded.is_some()));
    assert!(s.entries.iter().any(|e| e.path == "src/keep.log" && e.excluded.is_none()));
}
