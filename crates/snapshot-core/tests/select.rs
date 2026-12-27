mod common;

use common::fixture;
use snapshot_core::{Decision, Filters, Override, Overrides, Reason, Scan, ScanOptions, explain, scan, select};

fn scan_of(t: &tempfile::TempDir) -> Scan {
    scan(t.path(), &ScanOptions::default()).unwrap()
}

fn find<'a, 'b>(d: &'b [Decision<'a>], path: &str) -> &'b Decision<'a> {
    d.iter().find(|d| d.entry.path == path).unwrap_or_else(|| panic!("no decision for {path}"))
}

fn included(s: &Scan, f: &Filters, o: &Overrides) -> Vec<(String, bool)> {
    select(s, f, o).unwrap().iter().map(|d| (d.entry.path.clone(), d.included)).collect()
}

#[test]
fn toggle_off_then_on_returns_same_result() {
    let t = fixture(&[("src/a.rs", b"fn a() {}"), ("src/b.md", b"# b"), ("README.md", b"hi"), ("big.txt", &[b'x'; 300])]);
    let s = scan_of(&t);
    let none = Overrides::new();
    let default = included(&s, &Filters::default(), &none);
    let changed = [
        Filters { max_size: Some(100), ..Filters::default() },
        Filters { disabled_extensions: ["rs".to_string()].into(), ..Filters::default() },
        Filters { exclude_globs: vec!["src/**".into()], ..Filters::default() },
        Filters { include_globs: vec!["*.md".into()], ..Filters::default() },
    ];
    for f in changed {
        assert_ne!(included(&s, &f, &none), default, "filter {f:?} changed nothing");
        assert_eq!(included(&s, &Filters::default(), &none), default);
    }
}

#[test]
fn size_limit_boundaries() {
    let t = fixture(&[("ten.txt", &[b'x'; 10]), ("eleven.txt", &[b'x'; 11]), ("zero.txt", b"")]);
    let s = scan_of(&t);
    let none = Overrides::new();
    let d = select(&s, &Filters { max_size: Some(10), ..Filters::default() }, &none).unwrap();
    assert!(find(&d, "ten.txt").included);
    assert!(find(&d, "zero.txt").included);
    assert!(!find(&d, "eleven.txt").included);
    assert_eq!(find(&d, "eleven.txt").rule, Some(Reason::TooLarge { size: 11, limit: 10 }));
    let d = select(&s, &Filters { max_size: None, ..Filters::default() }, &none).unwrap();
    assert!(d.iter().all(|d| d.included));
}

#[test]
fn extension_filter() {
    let t = fixture(&[("a.test.js", b""), ("B.JS", b""), ("Makefile", b"")]);
    let s = scan_of(&t);
    let f = Filters { disabled_extensions: ["js".to_string()].into(), ..Filters::default() };
    let none = Overrides::new();
    let d = select(&s, &f, &none).unwrap();
    assert_eq!(find(&d, "a.test.js").rule, Some(Reason::Extension { ext: "js".into() }));
    assert_eq!(find(&d, "B.JS").rule, Some(Reason::Extension { ext: "js".into() }));
    assert!(find(&d, "Makefile").included);
}

#[test]
fn exclude_beats_include_glob() {
    let t = fixture(&[("src/gen/a.rs", b""), ("src/a.rs", b""), ("README.md", b"")]);
    let s = scan_of(&t);
    let f = Filters { include_globs: vec!["src/**".into()], exclude_globs: vec!["src/gen/**".into()], ..Filters::default() };
    let none = Overrides::new();
    let d = select(&s, &f, &none).unwrap();
    assert_eq!(find(&d, "src/gen/a.rs").rule, Some(Reason::ExcludeGlob { pattern: "src/gen/**".into() }));
    assert_eq!(find(&d, "README.md").rule, Some(Reason::NotInIncludeGlobs));
    assert!(find(&d, "src/a.rs").included);
}

#[test]
fn binary_excluded() {
    let t = fixture(&[("x.bin", b"a\x00b")]);
    let s = scan_of(&t);
    let none = Overrides::new();
    let d = select(&s, &Filters::default(), &none).unwrap();
    assert_eq!(find(&d, "x.bin").rule, Some(Reason::Binary));
    assert!(!find(&d, "x.bin").included);
}

#[test]
fn override_include_beats_rule() {
    let t = fixture(&[(".gitignore", b"a.log"), ("a.log", b"")]);
    let s = scan_of(&t);
    let o: Overrides = [("a.log".to_string(), Override::Include)].into();
    let d = select(&s, &Filters::default(), &o).unwrap();
    let a = find(&d, "a.log");
    assert!(a.included);
    assert!(matches!(a.rule, Some(Reason::IgnoreFile { .. })));
    assert_eq!(a.overridden_by, Some("a.log"));
}

#[test]
fn override_exclude_beats_inclusion() {
    let t = fixture(&[("src/a.rs", b"")]);
    let s = scan_of(&t);
    let o: Overrides = [("src".to_string(), Override::Exclude)].into();
    let d = select(&s, &Filters::default(), &o).unwrap();
    let a = find(&d, "src/a.rs");
    assert!(!a.included);
    assert_eq!(a.rule, None);
    assert_eq!(a.overridden_by, Some("src"));
}

#[test]
fn nearest_override_wins() {
    let t = fixture(&[("src/keep.rs", b""), ("src/drop.rs", b"")]);
    let s = scan_of(&t);
    let o: Overrides =
        [("src".to_string(), Override::Exclude), ("src/keep.rs".to_string(), Override::Include)].into();
    let d = select(&s, &Filters::default(), &o).unwrap();
    assert!(find(&d, "src/keep.rs").included);
    assert!(!find(&d, "src/drop.rs").included);
}

#[test]
fn overrides_survive_rescan() {
    let t = fixture(&[("a.rs", b""), ("b.rs", b"")]);
    let o: Overrides = [("a.rs".to_string(), Override::Exclude)].into();
    let before = included(&scan_of(&t), &Filters::default(), &o);
    std::fs::write(t.path().join("c.rs"), b"").unwrap();
    let after = included(&scan_of(&t), &Filters::default(), &o);
    let after: Vec<_> = after.into_iter().filter(|(p, _)| p != "c.rs").collect();
    assert_eq!(before, after);
}

#[test]
fn explain_inside_pruned_dir() {
    let t = fixture(&[("node_modules/x/y.js", b"")]);
    let s = scan_of(&t);
    let none = Overrides::new();
    let d = select(&s, &Filters::default(), &none).unwrap();
    assert_eq!(explain(&d, "node_modules/x/y.js").unwrap().entry.path, "node_modules");
    assert!(explain(&d, "nope").is_none());
}

#[test]
fn bad_glob_is_error() {
    let t = fixture(&[("a.rs", b"")]);
    let f = Filters { exclude_globs: vec!["a/[b".into()], ..Filters::default() };
    assert!(select(&scan_of(&t), &f, &Overrides::new()).is_err());
}

#[test]
fn inherited_include_leaves_rules_in_charge() {
    let t = fixture(&[
        (".gitignore", b"*.log"),
        ("src/a.rs", b""),
        ("src/y.log", b""),
        ("src/x.bin", b"a\x00b"),
        ("src/sub/z.rs", b""),
        ("w.rs", b""),
    ]);
    let s = scan_of(&t);
    let get = |o: &Overrides, f: &Filters, path: &str| {
        let d = select(&s, f, o).unwrap();
        let d = find(&d, path);
        (d.included, d.overridden_by.map(str::to_string))
    };
    let folder: Overrides = [("src".to_string(), Override::Include)].into();
    assert_eq!(get(&folder, &Filters::default(), "src/a.rs"), (true, None));
    assert_eq!(get(&folder, &Filters::default(), "src/y.log"), (false, None));
    assert_eq!(get(&folder, &Filters::default(), "src/x.bin"), (false, None));
    // nor does it widen a git / open-tabs restriction
    let only = Filters { only: Some(["w.rs".to_string()].into()), ..Filters::default() };
    assert_eq!(get(&folder, &only, "src/a.rs"), (false, None));
    // an include on the exact path still beats the rule
    let exact: Overrides = [("src/y.log".to_string(), Override::Include)].into();
    assert_eq!(get(&exact, &Filters::default(), "src/y.log"), (true, Some("src/y.log".into())));
    // a nested folder include cancels a folder exclude above it
    let nested: Overrides = [("src".to_string(), Override::Exclude), ("src/sub".to_string(), Override::Include)].into();
    assert_eq!(get(&nested, &Filters::default(), "src/sub/z.rs"), (true, None));
    assert_eq!(get(&nested, &Filters::default(), "src/a.rs"), (false, Some("src".into())));
}

#[test]
fn binary_cannot_be_forced_in() {
    let t = fixture(&[("x.bin", b"a\x00b"), ("big.txt", &[b'x'; 300])]);
    let s = scan_of(&t);
    let o: Overrides = [("x.bin".to_string(), Override::Include), ("big.txt".to_string(), Override::Include)].into();
    let f = Filters { max_size: Some(100), ..Filters::default() };
    let d = select(&s, &f, &o).unwrap();
    let bin = find(&d, "x.bin");
    assert!(!bin.included && bin.locked() && bin.overridden_by.is_none());
    // too large is a preference, not a fact: the user may still add it
    let big = find(&d, "big.txt");
    assert!(big.included && !big.locked());
}

#[test]
fn globs_match_like_gitignore() {
    let t = fixture(&[("a.rs", b""), ("src/b.rs", b""), ("src/deep/c.rs", b""), ("src/d.md", b""), ("tests/src/e.md", b"")]);
    let s = scan_of(&t);
    let none = Overrides::new();
    let with = |glob: &str| -> Vec<String> {
        let f = Filters { include_globs: vec![glob.into()], ..Filters::default() };
        let d = select(&s, &f, &none).unwrap();
        d.iter().filter(|d| d.included && !d.entry.is_dir).map(|d| d.entry.path.clone()).collect()
    };
    assert_eq!(with("*.rs"), ["a.rs", "src/b.rs", "src/deep/c.rs"]);
    assert_eq!(with("/*.rs"), ["a.rs"]);
    assert_eq!(with("src/*.rs"), ["src/b.rs"]);
    for folder in ["src/deep", "src/deep/", "./src/deep", "deep"] {
        assert_eq!(with(folder), ["src/deep/c.rs"], "{folder}");
    }
    let f = Filters { exclude_globs: vec!["*.md".into(), "src".into()], ..Filters::default() };
    let d = select(&s, &f, &none).unwrap();
    assert_eq!(find(&d, "src/b.rs").rule, Some(Reason::ExcludeGlob { pattern: "src".into() }));
    assert!(find(&d, "a.rs").included);
}
