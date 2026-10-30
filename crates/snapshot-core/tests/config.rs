mod common;

use common::fixture;
use snapshot_core::config::{Layer, load, parse, resolve};
use snapshot_core::render::Format;
use snapshot_core::{Filters, Override, ScanOptions};

fn layer(text: &str) -> Layer {
    parse(text, ".snapshot.toml").unwrap().0
}

#[test]
fn defaults_when_no_files() {
    let r = resolve(Layer::default()).unwrap();
    let (s, f) = (ScanOptions::default(), Filters::default());
    assert_eq!((r.scan.use_ignore_files, r.scan.include_hidden), (s.use_ignore_files, s.include_hidden));
    assert_eq!(r.scan.default_ignores, s.default_ignores);
    assert_eq!(r.filters.max_size, f.max_size);
    assert_eq!(r.options.format, Format::Markdown);
    assert!(r.options.transform.strip_comments);
    assert_eq!(r.model.name, "gpt-4o");
    assert!(r.overrides.is_empty());
}

#[test]
fn precedence() {
    let user = fixture(&[("config.toml", b"[output]\nformat = \"xml\"\n[filters]\nmax_size_kb = 10\n")]);
    let project = fixture(&[(
        ".snapshot.toml",
        b"[output]\nformat = \"json\"\n[profiles.p.output]\nline_numbers = true\n",
    )]);
    let (merged, warnings) = load(project.path(), Some(user.path()), Some("p")).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let r = resolve(merged.clone()).unwrap();
    assert_eq!(r.options.format, Format::Json);
    assert_eq!(r.filters.max_size, Some(10 * 1024));
    assert!(r.options.transform.line_numbers);
    let cli = layer("[output]\nformat = \"txt\"\n");
    assert_eq!(resolve(merged.merge(cli)).unwrap().options.format, Format::Text);
}

#[test]
fn project_profile_wins_over_user_profile() {
    let user = fixture(&[("config.toml", b"[profiles.p.output]\nformat = \"xml\"\n")]);
    let project = fixture(&[(".snapshot.toml", b"[profiles.p.output]\nformat = \"txt\"\n")]);
    let (merged, _) = load(project.path(), Some(user.path()), Some("p")).unwrap();
    assert_eq!(resolve(merged).unwrap().options.format, Format::Text);
}

#[test]
fn unknown_key_warns() {
    let (_, warnings) = parse("[output]\nformatt = \"xml\"\n", ".snapshot.toml").unwrap();
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].message.contains("output.formatt"), "{:?}", warnings[0]);
}

#[test]
fn wrong_type_errors_with_line() {
    let e = parse("[filters]\nmax_size_kb = \"big\"\n", ".snapshot.toml").unwrap_err();
    assert!(e.contains(".snapshot.toml") && e.contains("max_size_kb") && e.contains("line 2"), "{e}");
}

#[test]
fn future_version_errors() {
    let e = parse("version = 2\n", ".snapshot.toml").unwrap_err();
    assert!(e.contains("unsupported config version 2"), "{e}");
}

#[test]
fn unknown_profile_lists_names() {
    let project = fixture(&[(".snapshot.toml", b"[profiles.small.output]\ntree = false\n")]);
    let e = load(project.path(), None, Some("big")).unwrap_err();
    assert!(e.contains("big") && e.contains("small"), "{e}");
}

#[test]
fn overrides_become_select_overrides() {
    let r = resolve(layer("[overrides]\ninclude = [\"a.log\"]\nexclude = [\"src\"]\n")).unwrap();
    assert_eq!(r.overrides.get("a.log"), Some(&Override::Include));
    assert_eq!(r.overrides.get("src"), Some(&Override::Exclude));
}

#[test]
fn bad_enum_value_is_clear() {
    let e = resolve(layer("[output]\nformat = \"pdf\"\n")).unwrap_err();
    assert!(e.contains("output.format") && e.contains("md, xml, txt or json"), "{e}");
}

#[test]
fn unreadable_config_is_an_error() {
    let project = fixture(&[(".snapshot.toml", &[0xFF, 0xFE, b'v', 0, b'=', 0])]);
    let e = load(project.path(), None, None).unwrap_err();
    assert!(e.contains(".snapshot.toml"), "{e}");
}
