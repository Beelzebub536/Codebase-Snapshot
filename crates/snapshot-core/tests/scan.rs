mod common;

use common::fixture;
use snapshot_core::{Entry, Reason, ScanOptions, scan};

fn entry<'a>(entries: &'a [Entry], path: &str) -> &'a Entry {
    entries.iter().find(|e| e.path == path).unwrap_or_else(|| panic!("no entry {path}"))
}

#[test]
fn lists_files_sorted_with_relative_slash_paths() {
    let t = fixture(&[("a/b.rs", b""), ("a/a.rs", b""), ("z.rs", b"")]);
    let s = scan(t.path(), &ScanOptions::default()).unwrap();
    let paths: Vec<_> = s.entries.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(paths, ["a", "a/a.rs", "a/b.rs", "z.rs"]);
    assert!(s.entries[0].is_dir);
}

#[test]
fn ignored_dir_is_pruned_and_explained() {
    let t = fixture(&[("node_modules/x/y.js", b""), ("main.js", b"")]);
    let s = scan(t.path(), &ScanOptions::default()).unwrap();
    let nm = entry(&s.entries, "node_modules");
    assert!(nm.is_dir);
    assert_eq!(nm.excluded, Some(Reason::DefaultIgnore { pattern: "node_modules/".into() }));
    assert!(!s.entries.iter().any(|e| e.path.starts_with("node_modules/")));
}

#[test]
fn dotfiles_included_by_default() {
    let t = fixture(&[(".github/workflows/ci.yml", b""), (".env.example", b""), (".env", b"")]);
    let s = scan(t.path(), &ScanOptions::default()).unwrap();
    assert_eq!(entry(&s.entries, ".github/workflows/ci.yml").excluded, None);
    assert_eq!(entry(&s.entries, ".env.example").excluded, None);
    assert!(!s.entries.iter().any(|e| e.path == ".env"));
}

#[test]
fn no_hidden_excludes_dotfiles() {
    let t = fixture(&[(".github/ci.yml", b"")]);
    let opts = ScanOptions { include_hidden: false, ..ScanOptions::default() };
    let s = scan(t.path(), &opts).unwrap();
    assert_eq!(entry(&s.entries, ".github").excluded, Some(Reason::Hidden));
    assert!(!s.entries.iter().any(|e| e.path == ".github/ci.yml"));
}

#[test]
fn use_ignore_files_false_ignores_gitignore() {
    let t = fixture(&[(".gitignore", b"*.rs"), ("a.rs", b"")]);
    let on = scan(t.path(), &ScanOptions::default()).unwrap();
    assert!(entry(&on.entries, "a.rs").excluded.is_some());
    let opts = ScanOptions { use_ignore_files: false, ..ScanOptions::default() };
    let off = scan(t.path(), &opts).unwrap();
    assert_eq!(entry(&off.entries, "a.rs").excluded, None);
}

#[test]
fn binary_and_language_filled() {
    let t = fixture(&[("logo.png", b"\x89PNG\x00\x00"), ("main.rs", b"fn main() {}\n")]);
    let s = scan(t.path(), &ScanOptions::default()).unwrap();
    assert!(entry(&s.entries, "logo.png").binary);
    let main = entry(&s.entries, "main.rs");
    assert!(!main.binary);
    assert_eq!(main.language, Some("rust"));
    assert_eq!(main.size, 13);
}

#[test]
fn root_errors() {
    let t = fixture(&[("file.txt", b"")]);
    assert!(scan(&t.path().join("missing"), &ScanOptions::default()).is_err());
    assert!(scan(&t.path().join("file.txt"), &ScanOptions::default()).is_err());
}

#[test]
fn deterministic() {
    let t = fixture(&[("b/x.rs", b""), ("a.log", b""), ("c/", b""), ("A.rs", b"")]);
    let key = |s: snapshot_core::Scan| -> Vec<_> { s.entries.into_iter().map(|e| (e.path, e.excluded)).collect() };
    let first = key(scan(t.path(), &ScanOptions::default()).unwrap());
    let second = key(scan(t.path(), &ScanOptions::default()).unwrap());
    assert_eq!(first, second);
}

#[cfg(unix)]
#[test]
fn symlink_not_followed() {
    let t = fixture(&[("a.rs", b"")]);
    std::os::unix::fs::symlink(".", t.path().join("loop")).unwrap();
    let s = scan(t.path(), &ScanOptions::default()).unwrap();
    assert_eq!(entry(&s.entries, "loop").excluded, Some(Reason::Symlink));
}

#[cfg(unix)]
#[test]
fn unreadable_dir_becomes_warning() {
    use std::os::unix::fs::PermissionsExt;
    let t = fixture(&[("secret/x.rs", b""), ("ok.rs", b"")]);
    let secret = t.path().join("secret");
    std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read_dir(&secret).is_ok() {
        return; // running as root: permissions are not enforced
    }
    let s = scan(t.path(), &ScanOptions::default()).unwrap();
    std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(s.warnings.iter().any(|w| w.path == "secret"));
    assert!(s.entries.iter().any(|e| e.path == "ok.rs"));
}

#[cfg(windows)]
#[test]
fn unreadable_dir_is_excluded_on_windows() {
    let t = fixture(&[("secret/x.rs", b""), ("ok.rs", b"")]);
    let secret = t.path().join("secret");
    let user = std::env::var("USERNAME").unwrap();
    let icacls = |args: &[&str]| std::process::Command::new("icacls").arg(&secret).args(args).output().unwrap();
    assert!(icacls(&["/deny", &format!("{user}:(RD)")]).status.success());
    let s = scan(t.path(), &ScanOptions::default()).unwrap();
    icacls(&["/remove:d", &user]);
    assert!(s.warnings.iter().any(|w| w.path == "secret"));
    assert_eq!(entry(&s.entries, "secret").excluded, Some(Reason::Unreadable));
    assert!(s.entries.iter().any(|e| e.path == "ok.rs"));
}

#[test]
fn non_utf8_ignore_line_keeps_other_lines() {
    let t = fixture(&[(".gitignore", b"# caf\xe9 notes\n*.tmp\n"), ("a.tmp", b"")]);
    let s = scan(t.path(), &ScanOptions::default()).unwrap();
    assert!(entry(&s.entries, "a.tmp").excluded.is_some());
}

/// Secrets are never listed: no ignore file, flag, config or override can bring them back.
#[test]
fn never_list_is_never_listed() {
    let t = fixture(&[
        (".gitignore", b"!.env\n!*.pem\n"),
        (".env", b"SECRET=1"),
        (".env.local", b"SECRET=1"),
        ("prod.env", b"SECRET=1"),
        (".envrc", b"export SECRET=1"),
        ("example.env", b"KEY="),
        (".env.example", b"KEY="),
        (".env.sample", b"KEY="),
        ("keys/id_rsa", b"private"),
        ("keys/id_rsa.pub", b"public"),
        ("cert.pem", b"cert"),
        ("server.key", b"key"),
        (".ssh/config", b"Host x"),
        (".aws/credentials", b"secret"),
        (".aws/config", b"region"),
        ("infra/terraform.tfstate", b"{}"),
        (".npmrc", b"//registry:_authToken=x"),
        ("a.rs", b""),
    ]);
    let all_rules_off = ScanOptions { use_ignore_files: false, include_hidden: true, default_ignores: String::new() };
    for opts in [ScanOptions::default(), all_rules_off] {
        let s = scan(t.path(), &opts).unwrap();
        let paths: Vec<&str> = s.entries.iter().map(|e| e.path.as_str()).collect();
        for never in [".env", ".env.local", "prod.env", ".envrc", "keys/id_rsa", "cert.pem", "server.key", ".ssh", ".aws/credentials", "infra/terraform.tfstate", ".npmrc"] {
            assert!(!paths.contains(&never), "{never} listed: {paths:?}");
        }
        for kept in ["example.env", ".env.example", ".env.sample", "keys/id_rsa.pub", ".aws/config", "a.rs"] {
            assert!(paths.contains(&kept), "{kept} missing: {paths:?}");
        }
        // An override cannot pick what was never listed.
        let o: snapshot_core::Overrides = [(".env".to_string(), snapshot_core::Override::Include)].into();
        let d = snapshot_core::select(&s, &snapshot_core::Filters::default(), &o).unwrap();
        assert!(d.iter().all(|d| d.entry.path != ".env"));
    }
}

/// Reading a named pipe blocks until someone writes to it: the scan must not touch it.
#[cfg(unix)]
#[test]
fn named_pipe_does_not_hang() {
    let t = fixture(&[("a.rs", b"")]);
    assert!(std::process::Command::new("mkfifo").arg(t.path().join("pipe")).status().unwrap().success());
    let s = scan(t.path(), &ScanOptions::default()).unwrap();
    assert_eq!(entry(&s.entries, "pipe").excluded, Some(Reason::Special));
}

/// Scanning a subfolder of a repository still honours the repository's own rules.
#[test]
fn rules_above_the_scan_root_apply_inside_a_repository() {
    let files: &[(&str, &[u8])] =
        &[(".gitignore", b"notes.txt\n/sub/top.txt\n"), ("sub/notes.txt", b""), ("sub/top.txt", b""), ("sub/a.rs", b"")];
    let t = fixture(files);
    let excluded = |t: &tempfile::TempDir| -> Vec<String> {
        let s = scan(&t.path().join("sub"), &ScanOptions::default()).unwrap();
        s.entries.into_iter().filter(|e| e.excluded.is_some()).map(|e| e.path).collect()
    };
    assert!(excluded(&t).is_empty(), "not a repository: files above the project do not matter");
    std::fs::create_dir(t.path().join(".git")).unwrap();
    assert_eq!(excluded(&t), ["notes.txt", "top.txt"]);
}

#[test]
fn git_info_exclude_applies_also_in_a_worktree() {
    let t = fixture(&[
        ("main/.git/info/exclude", b"private.md\n"),
        ("main/.git/worktrees/wt/commondir", b"../..\n"),
        ("main/private.md", b""),
        ("wt/.git", b"gitdir: ../main/.git/worktrees/wt\n"),
        ("wt/private.md", b""),
        ("wt/a.rs", b""),
    ]);
    for root in ["main", "wt"] {
        let s = scan(&t.path().join(root), &ScanOptions::default()).unwrap();
        assert!(entry(&s.entries, "private.md").excluded.is_some(), "{root}");
    }
}
