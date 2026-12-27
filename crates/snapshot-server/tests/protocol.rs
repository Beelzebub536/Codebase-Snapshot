//! Scripted JSON-RPC client driving the real server binary.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

struct Server {
    child: Child,
    stdin: Option<ChildStdin>,
    out: BufReader<ChildStdout>,
    next_id: u64,
    /// Notifications seen while waiting for responses.
    notes: Vec<Value>,
}

impl Server {
    fn start() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_snapshot-server"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take();
        let out = BufReader::new(child.stdout.take().unwrap());
        Server { child, stdin, out, next_id: 1, notes: Vec::new() }
    }

    fn started() -> Self {
        let mut s = Self::start();
        let r = s.request("initialize", json!({"protocolVersion": 1}));
        assert_eq!(r["result"]["protocolVersion"], 1, "{r}");
        s
    }

    fn send_raw(&mut self, line: &str) {
        let stdin = self.stdin.as_mut().unwrap();
        writeln!(stdin, "{line}").unwrap();
        stdin.flush().unwrap();
    }

    fn send_bytes(&mut self, bytes: &[u8]) {
        let stdin = self.stdin.as_mut().unwrap();
        stdin.write_all(bytes).unwrap();
        stdin.flush().unwrap();
    }

    fn read(&mut self) -> Value {
        let mut line = String::new();
        assert!(self.out.read_line(&mut line).unwrap() > 0, "server closed stdout");
        serde_json::from_str(&line).unwrap()
    }

    /// Sends a request and returns its response (result or error), collecting notifications on the way.
    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        self.send_raw(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string());
        loop {
            let msg = self.read();
            if msg.get("id") == Some(&json!(id)) {
                return msg;
            }
            self.notes.push(msg);
        }
    }

    fn result(&mut self, method: &str, params: Value) -> Value {
        let r = self.request(method, params);
        assert!(r.get("error").is_none(), "{method}: {r}");
        r["result"].clone()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

fn fixture() -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    for (path, text) in [
        ("src/a.rs", "fn a() {}\n"),
        ("src/b.rs", "fn b() {}\n"),
        ("node_modules/x.js", "x\n"),
        ("a.log", "log\n"),
        (".gitignore", "*.log\n"),
    ] {
        let p = t.path().join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }
    t
}

fn node<'a>(children: &'a Value, name: &str) -> &'a Value {
    children.as_array().unwrap().iter().find(|n| n["name"] == name).unwrap_or_else(|| panic!("no {name} in {children}"))
}

fn children(s: &mut Server, root: &std::path::Path, path: &str, settings: Value) -> Value {
    s.result("children", json!({"root": root, "path": path, "settings": settings}))
}

#[test]
fn initialize_reports_version() {
    let mut s = Server::start();
    let r = s.result("initialize", json!({"protocolVersion": 1}));
    assert_eq!(r["protocolVersion"], 1);
    assert_eq!(r["serverVersion"], env!("CARGO_PKG_VERSION"));
}

#[test]
fn wrong_protocol_version() {
    let mut s = Server::start();
    let r = s.request("initialize", json!({"protocolVersion": 99}));
    assert_eq!(r["error"]["code"], -32001, "{r}");
    assert!(r["error"]["message"].as_str().unwrap().contains("99"));
}

#[test]
fn requires_initialize() {
    let mut s = Server::start();
    let r = s.request("children", json!({"root": ".", "path": ""}));
    assert_eq!(r["error"]["code"], -32002, "{r}");
}

#[test]
fn malformed_line_gets_parse_error() {
    let mut s = Server::started();
    s.send_raw("{not json");
    let r = s.read();
    assert_eq!(r["error"]["code"], -32700, "{r}");
    assert_eq!(r["id"], Value::Null);
    // still alive
    s.result("refresh", json!({"root": "."}));
}

#[test]
fn unknown_method() {
    let mut s = Server::started();
    assert_eq!(s.request("nope", json!({}))["error"]["code"], -32601);
}

#[test]
fn children_root_level() {
    let t = fixture();
    let mut s = Server::started();
    let c = children(&mut s, t.path(), "", json!({}));
    let nm = node(&c, "node_modules");
    assert_eq!(nm["isDir"], true);
    assert_eq!(nm["state"], "unchecked");
    assert_eq!(nm["reason"], "default ignore (`node_modules/`)");
    assert_eq!(node(&c, "src")["state"], "checked");
    assert_eq!(node(&c, "a.log")["state"], "unchecked");
    let src = children(&mut s, t.path(), "src", json!({}));
    assert_eq!(node(&src, "a.rs")["path"], "src/a.rs");
}

#[test]
fn folder_partial_state() {
    let t = fixture();
    let mut s = Server::started();
    let c = children(&mut s, t.path(), "", json!({"overrides": {"src/b.rs": "exclude"}}));
    assert_eq!(node(&c, "src")["state"], "partial");
}

#[test]
fn folder_toggle_round_trip() {
    // Rule-excluded files inside the folder: rechecking it must not pull them in.
    let t = fixture();
    fs::write(t.path().join("src/.env"), "SECRET=1\n").unwrap();
    fs::write(t.path().join("src/c.log"), "log\n").unwrap();
    fs::write(t.path().join("src/d.bin"), b"a\x00b").unwrap();
    let mut s = Server::started();
    let before = children(&mut s, t.path(), "src", json!({}));
    assert!(!before.as_array().unwrap().iter().any(|n| n["name"] == ".env"), "secret listed: {before}");
    let off = children(&mut s, t.path(), "src", json!({"overrides": {"src": "exclude"}}));
    assert!(off.as_array().unwrap().iter().all(|n| n["state"] == "unchecked"), "{off}");
    // What the extension's toggle() sends when the folder is checked again.
    let after = children(&mut s, t.path(), "src", json!({"overrides": {"src": "include"}}));
    assert_eq!(before, after);
    // A folder include must not widen "open tabs" / "changed files" either.
    let tabs = s.result("count", json!({"root": t.path(), "settings": {"overrides": {"src": "include"}, "only": ["src/a.rs"]}}));
    assert_eq!(tabs["files"], 1, "{tabs}");
}

#[test]
fn explain_matches_cli_reason() {
    let t = fixture();
    let mut s = Server::started();
    let e = s.result("explain", json!({"root": t.path(), "path": "a.log", "settings": {}}));
    assert_eq!(e["included"], false);
    assert_eq!(e["reason"], "ignored by .gitignore (`*.log`)");
    let e = s.result("explain", json!({"root": t.path(), "path": "node_modules/x.js", "settings": {}}));
    assert_eq!(e["inside"], "node_modules");
}

#[test]
fn settings_layer_applies() {
    let t = fixture();
    let mut s = Server::started();
    let c = children(&mut s, t.path(), "src", json!({"layer": {"filters": {"disabled_extensions": ["rs"]}}}));
    assert_eq!(node(&c, "a.rs")["state"], "unchecked");
    assert_eq!(node(&c, "a.rs")["reason"], "extension .rs is off");
}

#[test]
fn exits_when_stdin_closes() {
    let mut s = Server::started();
    drop(s.stdin.take());
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(5) {
        if s.child.try_wait().unwrap().is_some() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("server still running 5 s after stdin closed");
}

#[test]
fn count_matches_generate() {
    let t = fixture();
    let mut s = Server::started();
    let c = s.result("count", json!({"root": t.path(), "settings": {}}));
    let g = s.result("generate", json!({"root": t.path(), "settings": {}}));
    assert_eq!(c["tokens"], g["tokens"]);
    assert_eq!(c["files"], 3); // .gitignore, src/a.rs, src/b.rs
    assert_eq!(c["model"], "gpt-4o");
    assert_eq!(c["exact"], true);
}

#[test]
fn generate_writes_file_and_summary() {
    let t = fixture();
    let mut s = Server::started();
    let g = s.result("generate", json!({"root": t.path(), "settings": {}}));
    let path = t.path().join("codebase_snapshot.md");
    assert_eq!(g["output"], path.to_str().unwrap());
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("### `src/a.rs`"));
    // running again must not include the previous output
    s.result("refresh", json!({"root": t.path()}));
    s.result("generate", json!({"root": t.path(), "settings": {"layer": {"output": {"format": "md"}}}}));
    assert!(!fs::read_to_string(&path).unwrap().contains("### `codebase_snapshot.md`"));
}

#[test]
fn only_paths_open_tabs() {
    let t = fixture();
    let mut s = Server::started();
    let out = t.path().join("tabs.md");
    s.result("generate", json!({"root": t.path(), "output": out, "settings": {"only": ["src/a.rs"]}}));
    let text = fs::read_to_string(out).unwrap();
    assert!(text.contains("### `src/a.rs`") && !text.contains("### `src/b.rs`"), "{text}");
}

#[test]
fn progress_notifications_arrive() {
    let t = fixture();
    let mut s = Server::started();
    let r = s.request("generate", json!({"root": t.path(), "settings": {}}));
    let id = r["id"].clone();
    assert!(s.notes.iter().any(|n| n["method"] == "progress" && n["params"]["requestId"] == id), "{:?}", s.notes);
}

#[test]
fn cancel_stops_generation() {
    let t = tempfile::tempdir().unwrap();
    for i in 0..3000 {
        let p = t.path().join(format!("d{}/f{i}.py", i % 30));
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, "# comment\ndef f():\n    return 1\n".repeat(20)).unwrap();
    }
    fs::write(t.path().join("codebase_snapshot.md"), "OLD").unwrap();
    let mut s = Server::started();
    let generate = json!({"jsonrpc": "2.0", "id": 100, "method": "generate", "params": {"root": t.path(), "settings": {}}});
    let cancel = json!({"jsonrpc": "2.0", "id": 101, "method": "cancel", "params": {"requestId": 100}});
    s.send_raw(&format!("{generate}\n{cancel}"));
    let mut generate_reply = None;
    while generate_reply.is_none() {
        let msg = s.read();
        if msg["id"] == 100 {
            generate_reply = Some(msg);
        }
    }
    let r = generate_reply.unwrap();
    assert_eq!(r["error"]["message"], "cancelled", "{r}");
    // The previous snapshot survives a cancelled run, and no temporary file is left behind.
    assert_eq!(fs::read_to_string(t.path().join("codebase_snapshot.md")).unwrap(), "OLD");
    let leftovers: Vec<_> = fs::read_dir(t.path()).unwrap().flatten().filter(|e| e.path().is_file()).collect();
    assert_eq!(leftovers.len(), 1, "{leftovers:?}");
}

#[test]
fn generate_sees_files_created_after_listing() {
    let t = fixture();
    let mut s = Server::started();
    children(&mut s, t.path(), "", json!({}));
    fs::write(t.path().join("src/c.rs"), "fn c() {}\n").unwrap();
    fs::remove_file(t.path().join("src/b.rs")).unwrap();
    s.result("generate", json!({"root": t.path(), "settings": {}}));
    let text = fs::read_to_string(t.path().join("codebase_snapshot.md")).unwrap();
    assert!(text.contains("### `src/c.rs`") && !text.contains("b.rs"), "{text}");
}

#[test]
fn invalid_utf8_line_gets_parse_error() {
    let mut s = Server::started();
    s.send_bytes(b"{\"id\":2,\"method\":\"x\xff\"}\n");
    assert_eq!(s.read()["error"]["code"], -32700);
    // still alive
    s.result("refresh", json!({"root": "."}));
}

#[test]
fn models_include_config_models() {
    let t = fixture();
    fs::write(t.path().join(".snapshot.toml"), "[models.mine]\ncontext_window = 1000\ntokenizer = \"estimate\"\nchars_per_token = 4.0\n").unwrap();
    let mut s = Server::started();
    let names = s.result("models", json!({"root": t.path(), "settings": {}}));
    let names: Vec<&str> = names.as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    assert!(names.contains(&"gpt-4o") && names.contains(&"mine"), "{names:?}");
}

#[test]
fn running_jobs_answer_before_exit() {
    let t = fixture();
    let mut s = Server::started();
    s.send_raw(&json!({"jsonrpc": "2.0", "id": 7, "method": "count", "params": {"root": t.path(), "settings": {}}}).to_string());
    drop(s.stdin.take());
    loop {
        let msg = s.read();
        if msg["id"] == 7 {
            assert!(msg["result"]["tokens"].as_u64().unwrap() > 0, "{msg}");
            break;
        }
    }
}

#[test]
fn find_matches_any_depth() {
    let t = fixture();
    let mut s = Server::started();
    let found = s.result("find", json!({"root": t.path(), "query": "A.RS", "settings": {}}));
    let paths: Vec<&str> = found.as_array().unwrap().iter().map(|n| n["path"].as_str().unwrap()).collect();
    assert_eq!(paths, ["src/a.rs"]);
    assert_eq!(found[0]["state"], "checked");
}

#[test]
fn find_is_capped() {
    let t = tempfile::tempdir().unwrap();
    for i in 0..300 {
        fs::write(t.path().join(format!("f{i}.txt")), "x").unwrap();
    }
    let mut s = Server::started();
    let found = s.result("find", json!({"root": t.path(), "query": "f", "settings": {}}));
    assert_eq!(found.as_array().unwrap().len(), 200);
}

#[test]
fn preview_shows_transformed_text() {
    let t = fixture();
    fs::write(t.path().join("src/a.rs"), "// hi\nfn a() {}\n").unwrap();
    let mut s = Server::started();
    let p = s.result("preview", json!({"root": t.path(), "path": "src/a.rs", "settings": {}}));
    assert_eq!(p["included"], true);
    assert_eq!(p["language"], "rust");
    assert_eq!(p["text"], "fn a() {}\n");
    assert!(p["tokens"].as_u64().unwrap() > 0);
}

#[test]
fn preview_excluded_file_gives_reason() {
    let t = fixture();
    fs::write(t.path().join("x.bin"), b"a\x00b").unwrap();
    fs::write(t.path().join(".env"), "SECRET=1").unwrap();
    let mut s = Server::started();
    let p = s.result("preview", json!({"root": t.path(), "path": "x.bin", "settings": {}}));
    assert_eq!(p["included"], false);
    assert_eq!(p["reason"], "binary");
    assert!(p.get("text").is_none_or(Value::is_null), "{p}");
    let inside = s.result("preview", json!({"root": t.path(), "path": "node_modules/x.js", "settings": {}}));
    assert!(inside["reason"].as_str().unwrap().starts_with("inside node_modules/"), "{inside}");
    let never = s.request("preview", json!({"root": t.path(), "path": ".env", "settings": {}}));
    assert!(never["error"]["message"].as_str().unwrap().contains("looks like a secret"), "{never}");
}

#[test]
fn profiles_lists_names() {
    let t = fixture();
    fs::write(t.path().join(".snapshot.toml"), "[profiles.small.output]\ntree = false\n").unwrap();
    let mut s = Server::started();
    assert_eq!(s.result("profiles", json!({"root": t.path()})), json!(["small"]));
}

#[test]
fn ignore_file_round_trip() {
    let t = fixture();
    let mut s = Server::started();
    assert_eq!(s.result("ignoreFile", json!({"root": t.path()}))["text"], "");
    children(&mut s, t.path(), "src", json!({})); // fills the scan cache
    s.result("saveIgnoreFile", json!({"root": t.path(), "text": "*.rs\n"}));
    assert_eq!(s.result("ignoreFile", json!({"root": t.path()}))["text"], "*.rs\n");
    let c = children(&mut s, t.path(), "src", json!({}));
    assert_eq!(node(&c, "a.rs")["reason"], "ignored by .snapshotignore (`*.rs`)");
}

#[test]
fn count_has_file_tokens() {
    let t = fixture();
    let mut s = Server::started();
    let c = s.result("count", json!({"root": t.path(), "settings": {}}));
    assert!(c["fileTokens"]["src/a.rs"].as_u64().unwrap() > 0, "{c}");
}

#[test]
fn generate_can_return_text() {
    let t = fixture();
    let mut s = Server::started();
    let g = s.result("generate", json!({"root": t.path(), "settings": {}, "text": true}));
    assert!(g["text"].as_str().unwrap().contains("### `src/a.rs`"));
}

#[test]
fn binary_node_is_locked() {
    let t = fixture();
    fs::write(t.path().join("x.bin"), b"a\x00b").unwrap();
    let mut s = Server::started();
    let c = children(&mut s, t.path(), "", json!({"overrides": {"x.bin": "include"}}));
    assert_eq!(node(&c, "x.bin")["locked"], true);
    assert_eq!(node(&c, "x.bin")["state"], "unchecked");
    assert_eq!(node(&c, "src")["locked"], false);
}

#[test]
fn copy_writes_no_file() {
    let t = fixture();
    let mut s = Server::started();
    let g = s.result("generate", json!({"root": t.path(), "settings": {}, "text": true}));
    assert!(g["text"].as_str().unwrap().contains("### `src/a.rs`"));
    assert!(g["output"].is_null(), "{g}");
    assert!(!t.path().join("codebase_snapshot.md").exists());
}

#[test]
fn count_reuses_the_cached_scan() {
    // Counting runs after every click: it must not rescan the project. Focus and generate rescan.
    let t = fixture();
    let mut s = Server::started();
    let before = s.result("count", json!({"root": t.path(), "settings": {}}))["files"].clone();
    fs::write(t.path().join("src/c.rs"), "fn c() {}\n").unwrap();
    assert_eq!(s.result("count", json!({"root": t.path(), "settings": {}}))["files"], before);
    s.result("refresh", json!({"root": t.path()}));
    assert_ne!(s.result("count", json!({"root": t.path(), "settings": {}}))["files"], before);
}

#[test]
fn symlinked_ignore_file_is_refused() {
    let t = fixture();
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("precious.txt");
    fs::write(&target, "keep me").unwrap();
    #[cfg(windows)]
    let linked = std::os::windows::fs::symlink_file(&target, t.path().join(".snapshotignore"));
    #[cfg(unix)]
    let linked = std::os::unix::fs::symlink(&target, t.path().join(".snapshotignore"));
    if linked.is_err() {
        return eprintln!("cannot create symlinks here (Windows needs Developer Mode); skipping");
    }
    let mut s = Server::started();
    assert!(s.request("ignoreFile", json!({"root": t.path()}))["error"].is_object());
    assert!(s.request("saveIgnoreFile", json!({"root": t.path(), "text": "x"}))["error"].is_object());
    assert_eq!(fs::read_to_string(&target).unwrap(), "keep me");
}
