use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn fixture() -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    for (path, contents) in [("src/main.rs", "fn main() {}\n"), ("node_modules/a.js", ""), ("a.log", ""), (".gitignore", "*.log\n")] {
        let p = t.path().join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, contents).unwrap();
    }
    t
}

fn run(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_snapshot")).arg(root).args(args).output().unwrap()
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn list_shows_included_and_reasons() {
    let t = fixture();
    let o = run(t.path(), &["--list"]);
    assert_eq!(o.status.code(), Some(0));
    let out = stdout(&o);
    assert!(out.contains("included  src/main.rs\n"), "{out}");
    assert!(out.contains("excluded  node_modules/  default ignore (`node_modules/`)\n"), "{out}");
    assert!(out.contains("excluded  a.log  ignored by .gitignore (`*.log`)\n"), "{out}");
}

#[test]
fn explain_file_inside_pruned_dir() {
    let t = fixture();
    let o = run(t.path(), &["--explain", "node_modules/a.js"]);
    assert_eq!(o.status.code(), Some(0));
    assert!(stdout(&o).starts_with("node_modules/a.js: excluded: inside node_modules/"), "{}", stdout(&o));
}

#[test]
fn explain_missing_path_exits_1() {
    let t = fixture();
    assert_eq!(run(t.path(), &["--explain", "nope.rs"]).status.code(), Some(1));
}

#[test]
fn bad_root_exits_1() {
    let t = fixture();
    for root in [t.path().join("missing"), t.path().join("a.log")] {
        let o = run(&root, &[]);
        assert_eq!(o.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&o.stderr).starts_with("error:"));
    }
}

#[test]
fn flags_change_selection() {
    let t = fixture();
    let out = stdout(&run(t.path(), &["--list", "--disable-ext", "rs"]));
    assert!(out.contains("excluded  src/main.rs  extension .rs is off\n"), "{out}");
    let out = stdout(&run(t.path(), &["--list", "--no-defaults"]));
    assert!(out.contains("included  node_modules/a.js\n"), "{out}");
}

#[test]
fn version_flag() {
    let o = Command::new(env!("CARGO_BIN_EXE_snapshot")).arg("--version").output().unwrap();
    assert_eq!(stdout(&o), "snapshot 0.1.0\n");
}

#[test]
fn relative_roots_apply_all_rules() {
    let t = fixture();
    fs::write(t.path().join("src/.gitignore"), "*.tmp\n").unwrap();
    fs::write(t.path().join("src/a.tmp"), "").unwrap();
    let bin = env!("CARGO_BIN_EXE_snapshot");
    let inside = Command::new(bin).current_dir(t.path()).arg("--list").output().unwrap();
    let parent = t.path().parent().unwrap();
    let name = t.path().file_name().unwrap().to_str().unwrap();
    let dotted = Command::new(bin).current_dir(parent).arg(format!("./{name}")).arg("--list").output().unwrap();
    for o in [inside, dotted] {
        let out = stdout(&o);
        assert!(out.contains("excluded  src/a.tmp  ignored by src/.gitignore"), "{out}");
        assert!(out.contains("excluded  node_modules/"), "{out}");
    }
}

#[test]
fn generates_default_file() {
    let t = fixture();
    let o = run(t.path(), &[]);
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
    let out = fs::read_to_string(t.path().join("codebase_snapshot.md")).unwrap();
    assert!(out.contains("### `src/main.rs`"), "{out}");
    assert!(String::from_utf8_lossy(&o.stderr).starts_with("wrote "));
}

#[test]
fn output_file_not_included_in_itself() {
    let t = fixture();
    let target = t.path().join("out.md");
    let target = target.to_str().unwrap();
    run(t.path(), &["-o", target]);
    run(t.path(), &["-o", target]);
    let out = fs::read_to_string(target).unwrap();
    assert!(!out.contains("### `out.md`"), "{out}");
}

#[test]
fn stdout_and_format() {
    let t = fixture();
    let o = run(t.path(), &["--stdout", "-f", "json"]);
    assert_eq!(o.status.code(), Some(0));
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert!(v["files"].as_array().unwrap().iter().any(|f| f["path"] == "src/main.rs"), "{v}");
    assert!(!t.path().join("codebase_snapshot.json").exists());
}

#[test]
fn keep_comments_flag() {
    let t = fixture();
    fs::write(t.path().join("src/main.rs"), "// hello\nfn main() {}\n").unwrap();
    assert!(!stdout(&run(t.path(), &["--stdout"])).contains("// hello"));
    assert!(stdout(&run(t.path(), &["--stdout", "--keep-comments"])).contains("// hello"));
}

#[cfg(windows)]
#[test]
fn output_file_excluded_when_path_case_differs() {
    let t = fixture();
    let shouted = t.path().to_str().unwrap().to_uppercase();
    let target = format!("{shouted}/OUT.md");
    run(t.path(), &["-o", &target]);
    run(t.path(), &["-o", &target]);
    let out = fs::read_to_string(&target).unwrap();
    assert!(!out.to_lowercase().contains("### `out.md`"), "{out}");
}
