mod common;

use common::{assert_golden, fixture, testdata};
use std::collections::BTreeMap;

use snapshot_core::render::Format;
use snapshot_core::tokens::{Model, model};
use snapshot_core::{Filters, Options, Overrides, ScanOptions, Summary, generate, scan, select};

fn gpt() -> Model {
    model("gpt-4o", &BTreeMap::new()).unwrap()
}

fn run(root: &std::path::Path, opts: &Options) -> (String, Summary) {
    let s = scan(root, &ScanOptions::default()).unwrap();
    let none = Overrides::new();
    let d = select(&s, &Filters::default(), &none).unwrap();
    let mut out = Vec::new();
    let summary = generate(&s, &d, opts, &gpt(), &mut out).unwrap();
    (String::from_utf8(out).unwrap(), summary)
}

#[test]
fn golden_every_format() {
    for format in [Format::Markdown, Format::Xml, Format::Text, Format::Json] {
        let (out, _) = run(&testdata("project"), &Options { format, ..Options::default() });
        assert_golden(&format!("golden/project.{}", format.extension()), &out);
    }
}

#[test]
fn one_thread_equals_many() {
    let many = run(&testdata("project"), &Options::default()).0;
    let pool = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap();
    let one = pool.install(|| run(&testdata("project"), &Options::default()).0);
    assert_eq!(one, many);
}

#[test]
fn summary_counts() {
    let (out, summary) = run(&testdata("project"), &Options::default());
    assert_eq!(summary.files, 5);
    assert_eq!(summary.bytes, out.len() as u64);
    assert!(summary.lines > 0);
    assert!(summary.warnings.is_empty(), "{:?}", summary.warnings);
}

#[test]
fn file_deleted_after_scan() {
    let t = fixture(&[("a.rs", b"fn a() {}\n"), ("b.rs", b"fn b() {}\n")]);
    let s = scan(t.path(), &ScanOptions::default()).unwrap();
    let none = Overrides::new();
    let d = select(&s, &Filters::default(), &none).unwrap();
    std::fs::remove_file(t.path().join("a.rs")).unwrap();
    let mut out = Vec::new();
    let summary = generate(&s, &d, &Options::default(), &gpt(), &mut out).unwrap();
    let out = String::from_utf8(out).unwrap();
    assert_eq!(summary.files, 1);
    assert!(summary.warnings.iter().any(|w| w.path == "a.rs"));
    assert!(!out.contains("### `a.rs`"));
    assert!(out.contains("### `b.rs`"));
}

#[test]
fn tokens_sum_and_per_file() {
    let (_, summary) = run(&testdata("project"), &Options::default());
    assert_eq!(summary.file_tokens.len(), 5);
    let per_file: usize = summary.file_tokens.iter().map(|(_, t)| t).sum();
    assert!(per_file > 0 && per_file < summary.tokens, "{per_file} vs {}", summary.tokens);
}

#[test]
fn what_changed_placeholder() {
    let (out, _) = run(&testdata("project"), &Options { what_changed: true, ..Options::default() });
    assert_eq!(out.matches("> **What changed:**").count(), 5);
}
