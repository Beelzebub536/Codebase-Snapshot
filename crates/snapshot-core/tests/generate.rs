mod common;

use common::{assert_golden, fixture, testdata};
use snapshot_core::render::Format;
use snapshot_core::{Filters, Options, Overrides, ScanOptions, Summary, generate, scan, select};

fn run(root: &std::path::Path, opts: &Options) -> (String, Summary) {
    let s = scan(root, &ScanOptions::default()).unwrap();
    let none = Overrides::new();
    let d = select(&s, &Filters::default(), &none).unwrap();
    let mut out = Vec::new();
    let summary = generate(&s, &d, opts, &mut out).unwrap();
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
    let summary = generate(&s, &d, &Options::default(), &mut out).unwrap();
    let out = String::from_utf8(out).unwrap();
    assert_eq!(summary.files, 1);
    assert!(summary.warnings.iter().any(|w| w.path == "a.rs"));
    assert!(!out.contains("### `a.rs`"));
    assert!(out.contains("### `b.rs`"));
}
