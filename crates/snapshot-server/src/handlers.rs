//! Request handlers. Selection is recomputed per request from the cached scan, so it never goes stale.

use std::collections::{BTreeSet, HashMap};
use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use snapshot_core::config::{Layer, load, resolve, user_config_dir};
use snapshot_core::git::{GitMode, changed_files};
use snapshot_core::tokens::{Model, model_names};
use snapshot_core::{
    Control, Decision, Filters, Options, Override, Overrides, Scan, ScanOptions, Summary, explain, generate_with, relative_to,
    scan, select,
};
use snapshot_core::decode::decode;
use snapshot_core::transform::transform;

use crate::{Error, Out, PROTOCOL_VERSION};

#[derive(Default)]
pub struct State {
    initialized: bool,
    /// One scan per (absolute root, scan options). `refresh` drops a root's scans.
    scans: Vec<(PathBuf, ScanOptions, Arc<Scan>)>,
    /// Running count/generate jobs by request id, for `cancel`.
    jobs: Arc<Mutex<HashMap<String, Arc<Control>>>>,
    workers: Vec<std::thread::JoinHandle<()>>,
}

/// Everything a request needs, after config files, the settings layer and overrides are merged.
struct Ctx {
    root: PathBuf,
    scan: Arc<Scan>,
    filters: Filters,
    overrides: Overrides,
    options: Options,
    model: Model,
}

impl State {
    /// Waits for running jobs so every request sent before stdin closed gets its answer.
    pub fn finish(self) {
        for w in self.workers {
            let _ = w.join();
        }
    }

    /// `None` = the reply is sent later by a worker thread.
    pub fn handle(&mut self, method: &str, p: &Value, id: Option<&Value>, out: &Out) -> Option<Result<Value, Error>> {
        if method == "initialize" {
            return Some(self.initialize(p));
        }
        if !self.initialized {
            return Some(Err(Error::new(-32002, "send `initialize` first")));
        }
        Some(match method {
            "refresh" => self.refresh(p),
            "children" => self.children(p),
            "explain" => self.explain(p),
            "models" => self.models(p),
            "find" => self.find(p),
            "preview" => self.preview(p),
            "profiles" => self.profiles(p),
            "ignoreFile" => self.ignore_file(p),
            "saveIgnoreFile" => self.save_ignore_file(p),
            "cancel" => self.cancel(p),
            "count" | "generate" => match self.start_job(method, p, id, out) {
                Ok(()) => return None,
                Err(e) => Err(e),
            },
            _ => Err(Error::new(-32601, format!("unknown method `{method}`"))),
        })
    }

    fn initialize(&mut self, p: &Value) -> Result<Value, Error> {
        let version = p.get("protocolVersion").and_then(Value::as_u64).unwrap_or(0);
        if version != PROTOCOL_VERSION {
            return Err(Error::new(
                -32001,
                format!("unsupported protocol version {version} (server speaks {PROTOCOL_VERSION})"),
            ));
        }
        self.initialized = true;
        Ok(json!({"protocolVersion": PROTOCOL_VERSION, "serverVersion": env!("CARGO_PKG_VERSION")}))
    }

    fn refresh(&mut self, p: &Value) -> Result<Value, Error> {
        let root = absolute(str_param(p, "root")?)?;
        self.scans.retain(|(r, _, _)| *r != root);
        Ok(Value::Null)
    }

    /// One folder level (`path` "" = root) with checkbox state and exclusion reasons.
    fn children(&mut self, p: &Value) -> Result<Value, Error> {
        let ctx = self.prepare(p)?;
        let decisions = select(&ctx.scan, &ctx.filters, &ctx.overrides).map_err(|e| e.to_string())?;
        let dir = str_param(p, "path")?.trim_matches('/');
        let stats = folder_stats(&decisions);
        Ok(decisions.iter().filter(|d| parent(&d.entry.path) == dir).map(|d| node_json(d, &stats)).collect())
    }

    /// Any entry whose path contains `query` (case-insensitive), at any depth, at most `limit`.
    fn find(&mut self, p: &Value) -> Result<Value, Error> {
        let ctx = self.prepare(p)?;
        let decisions = select(&ctx.scan, &ctx.filters, &ctx.overrides).map_err(|e| e.to_string())?;
        let query = str_param(p, "query")?.to_lowercase();
        let limit = p.get("limit").and_then(Value::as_u64).unwrap_or(200) as usize;
        let stats = folder_stats(&decisions);
        Ok(decisions
            .iter()
            .filter(|d| d.entry.path.to_lowercase().contains(&query))
            .take(limit)
            .map(|d| node_json(d, &stats))
            .collect())
    }

    /// One file as it will appear in the snapshot, or why it won't.
    fn preview(&mut self, p: &Value) -> Result<Value, Error> {
        let ctx = self.prepare(p)?;
        let decisions = select(&ctx.scan, &ctx.filters, &ctx.overrides).map_err(|e| e.to_string())?;
        let path = str_param(p, "path")?;
        let d = explain(&decisions, path).ok_or_else(|| format!("{path} is not in the scan"))?;
        let why = d.why();
        if d.entry.path != path.replace('\\', "/").trim_end_matches('/') {
            return Ok(json!({"included": false, "reason": format!("inside {}/, {why}", d.entry.path)}));
        }
        if !d.included || d.entry.is_dir {
            return Ok(json!({"included": d.included, "reason": (!why.is_empty()).then_some(why)}));
        }
        let bytes = std::fs::read(ctx.scan.root.join(&d.entry.path)).map_err(|e| format!("{path}: {e}"))?;
        let (text, _) = decode(&bytes);
        let (text, _) = transform(&text, d.entry.language, &ctx.options.transform);
        Ok(json!({"included": true, "language": d.entry.language, "tokens": ctx.model.count(&text), "text": text}))
    }

    fn profiles(&mut self, p: &Value) -> Result<Value, Error> {
        let root = absolute(str_param(p, "root")?)?;
        let (layer, _) = load(&root, user_config_dir().as_deref(), None)?;
        Ok(json!(layer.profiles.keys().collect::<Vec<_>>()))
    }

    fn ignore_file(&mut self, p: &Value) -> Result<Value, Error> {
        let path = snapshot_ignore(p)?;
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(format!("{}: {e}", path.display()).into()),
        };
        Ok(json!({"text": text}))
    }

    /// Writes `<root>/.snapshotignore` and nothing else, then rescans on the next request.
    fn save_ignore_file(&mut self, p: &Value) -> Result<Value, Error> {
        let path = snapshot_ignore(p)?;
        std::fs::write(&path, str_param(p, "text")?).map_err(|e| format!("{}: {e}", path.display()))?;
        self.refresh(p)
    }

    fn explain(&mut self, p: &Value) -> Result<Value, Error> {
        let ctx = self.prepare(p)?;
        let decisions = select(&ctx.scan, &ctx.filters, &ctx.overrides).map_err(|e| e.to_string())?;
        let path = str_param(p, "path")?;
        let d = explain(&decisions, path).ok_or_else(|| format!("{path} is not in the scan"))?;
        let why = d.why();
        let inside = (d.entry.path != path.replace('\\', "/").trim_end_matches('/')).then(|| d.entry.path.clone());
        Ok(json!({
            "included": d.included,
            "reason": (!why.is_empty()).then_some(why),
            "overriddenBy": d.overridden_by,
            "inside": inside,
        }))
    }

    /// Model names for a picker: built-in plus any defined in config or the settings layer.
    fn models(&mut self, p: &Value) -> Result<Value, Error> {
        let root = absolute(str_param(p, "root")?)?;
        let (base, _) = load(&root, user_config_dir().as_deref(), None)?;
        let layer = settings_layer(p.get("settings").unwrap_or(&Value::Null))?;
        Ok(json!(model_names(&base.merge(layer).models)))
    }

    fn cancel(&mut self, p: &Value) -> Result<Value, Error> {
        let id = p.get("requestId").map(Value::to_string).unwrap_or_default();
        if let Some(control) = self.jobs.lock().unwrap_or_else(|e| e.into_inner()).get(&id) {
            control.cancel.store(true, Ordering::Relaxed);
        }
        Ok(Value::Null) // unknown or finished jobs: nothing to do
    }

    /// `count` and `generate` run on a worker thread so `cancel` can arrive; the worker sends the reply.
    fn start_job(&mut self, method: &str, p: &Value, id: Option<&Value>, out: &Out) -> Result<(), Error> {
        let id = id.cloned().ok_or_else(|| Error::new(-32600, format!("`{method}` needs an id")))?;
        let generating = method == "generate";
        // A snapshot is always built from disk. Counts run after every click, so they reuse the cached scan;
        // clients call `refresh` when files may have changed (the desktop app does on window focus).
        if generating {
            self.refresh(p)?;
        }
        let mut ctx = self.prepare(p)?;
        let want_text = p.get("text").and_then(Value::as_bool).unwrap_or(false);
        let output = p.get("output").and_then(Value::as_str).map(PathBuf::from);
        // Copy (`text` without `output`) writes no file: it must not replace the snapshot on disk.
        let output = (generating && !(want_text && output.is_none())).then(|| {
            output.unwrap_or_else(|| ctx.root.join(format!("codebase_snapshot.{}", ctx.options.format.extension())))
        });
        if let Some(rel) = output.as_deref().and_then(|o| relative_to(&ctx.root, o)) {
            ctx.overrides.insert(rel, Override::Exclude);
        }
        let key = id.to_string();
        let notify = out.clone();
        let progress_id = id.clone();
        let control = Arc::new(Control {
            progress: Some(Box::new(move |done, total| {
                notify.send(&json!({"jsonrpc": "2.0", "method": "progress",
                    "params": {"requestId": progress_id, "done": done, "total": total}}));
            })),
            ..Control::default()
        });
        self.jobs.lock().unwrap_or_else(|e| e.into_inner()).insert(key.clone(), control.clone());
        let (jobs, out) = (self.jobs.clone(), out.clone());
        self.workers.retain(|w| !w.is_finished());
        self.workers.push(std::thread::spawn(move || {
            let result = catch_unwind(AssertUnwindSafe(|| run_job(&ctx, output.as_ref(), want_text, &control)))
                .unwrap_or_else(|_| Err(Error::new(-32603, "internal error while generating")));
            jobs.lock().unwrap_or_else(|e| e.into_inner()).remove(&key);
            out.reply(&id, result);
        }));
        Ok(())
    }

    fn prepare(&mut self, p: &Value) -> Result<Ctx, Error> {
        let root = absolute(str_param(p, "root")?)?;
        let settings = p.get("settings").cloned().unwrap_or_else(|| json!({}));
        let layer = settings_layer(&settings)?;
        let profile = settings.get("profile").and_then(Value::as_str);
        let (base, _warnings) = load(&root, user_config_dir().as_deref(), profile)?;
        let r = resolve(base.merge(layer))?;

        let mut overrides = r.overrides;
        for (path, v) in settings.get("overrides").and_then(Value::as_object).into_iter().flatten() {
            let o = match v.as_str() {
                Some("include") => Override::Include,
                Some("exclude") => Override::Exclude,
                _ => return Err(format!("settings.overrides.{path}: expected \"include\" or \"exclude\"").into()),
            };
            overrides.insert(path.clone(), o);
        }
        let mut filters = r.filters;
        let git = match settings.get("git").and_then(Value::as_str) {
            None => None,
            Some("changed") => Some(GitMode::Changed),
            Some("staged") => Some(GitMode::Staged),
            Some("untracked") => Some(GitMode::Untracked),
            Some(other) => return Err(format!("settings.git: unknown mode `{other}`").into()),
        };
        if let Some(mode) = git {
            filters.only = Some(changed_files(&root, &mode)?);
        }
        if let Some(list) = settings.get("only").and_then(Value::as_array) {
            let only: BTreeSet<String> = list.iter().filter_map(Value::as_str).map(str::to_string).collect();
            filters.only = Some(match filters.only {
                Some(git) => git.intersection(&only).cloned().collect(),
                None => only,
            });
        }
        let scan = self.scan(root.clone(), &r.scan)?;
        Ok(Ctx { root, scan, filters, overrides, options: r.options, model: r.model })
    }

    fn scan(&mut self, root: PathBuf, opts: &ScanOptions) -> Result<Arc<Scan>, Error> {
        if let Some((_, _, s)) = self.scans.iter().find(|(r, o, _)| *r == root && o == opts) {
            return Ok(s.clone());
        }
        let s = Arc::new(scan(&root, opts).map_err(|e| e.to_string())?);
        self.scans.push((root, opts.clone(), s.clone()));
        Ok(s)
    }
}

/// `<root>/.snapshotignore`; `root` must be an existing folder.
fn snapshot_ignore(p: &Value) -> Result<PathBuf, Error> {
    let root = absolute(str_param(p, "root")?)?;
    if !root.is_dir() {
        return Err(format!("{} is not a folder", root.display()).into());
    }
    let path = root.join(".snapshotignore");
    // A project could ship the file as a link to something else; reading or saving would then touch that file.
    if path.symlink_metadata().is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(format!("{} is a link; edit the file it points to directly", path.display()).into());
    }
    Ok(path)
}

/// (included files, all files) below every folder.
fn folder_stats<'a>(decisions: &'a [Decision]) -> HashMap<&'a str, (usize, usize)> {
    let mut stats: HashMap<&str, (usize, usize)> = HashMap::new();
    for d in decisions.iter().filter(|d| !d.entry.is_dir) {
        let path = d.entry.path.as_str();
        for (slash, _) in path.match_indices('/') {
            let s = stats.entry(&path[..slash]).or_default();
            s.0 += usize::from(d.included);
            s.1 += 1;
        }
    }
    stats
}

/// A tree node: checkbox state (folders aggregate their files) and the reason when excluded.
fn node_json(d: &Decision, stats: &HashMap<&str, (usize, usize)>) -> Value {
    let e = d.entry;
    let state = match (e.is_dir, stats.get(e.path.as_str())) {
        (true, Some(&(0, _))) => "unchecked",
        (true, Some(&(inc, all))) if inc == all => "checked",
        (true, Some(_)) => "partial",
        _ if d.included => "checked",
        _ => "unchecked",
    };
    let why = d.why();
    json!({
        "path": e.path,
        "name": e.path.rsplit('/').next().unwrap_or(&e.path),
        "isDir": e.is_dir,
        "state": state,
        "reason": (!why.is_empty()).then_some(why),
        "locked": d.locked(),
    })
}

fn settings_layer(settings: &Value) -> Result<Layer, Error> {
    match settings.get("layer") {
        Some(l) => Ok(serde_json::from_value(l.clone()).map_err(|e| format!("settings.layer: {e}"))?),
        None => Ok(Layer::default()),
    }
}

fn str_param<'a>(p: &'a Value, key: &str) -> Result<&'a str, Error> {
    p.get(key).and_then(Value::as_str).ok_or_else(|| Error::new(-32602, format!("missing string parameter `{key}`")))
}

fn absolute(root: &str) -> Result<PathBuf, Error> {
    std::path::absolute(root).map_err(|e| Error::from(format!("{root}: {e}")))
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

fn run_job(ctx: &Ctx, output: Option<&PathBuf>, want_text: bool, control: &Control) -> Result<Value, Error> {
    let decisions = select(&ctx.scan, &ctx.filters, &ctx.overrides).map_err(|e| e.to_string())?;
    let mut text = Vec::new();
    let summary = match output {
        None if want_text => generate_with(&ctx.scan, &decisions, &ctx.options, &ctx.model, &mut text, control),
        None => generate_with(&ctx.scan, &decisions, &ctx.options, &ctx.model, &mut std::io::sink(), control),
        Some(path) => {
            // Write beside the target and rename on success: a cancelled or failed run keeps the previous snapshot,
            // and two runs on the same output never delete each other's file.
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let name = path.file_name().map_or_else(|| "snapshot".into(), |n| n.to_string_lossy().into_owned());
            let tmp = path.with_file_name(format!("{name}.{}-{}.tmp", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            let file = File::create(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
            let mut writer = BufWriter::new(file);
            let result = generate_with(&ctx.scan, &decisions, &ctx.options, &ctx.model, &mut writer, control)
                .and_then(|s| std::io::Write::flush(&mut writer).map(|_| s));
            drop(writer);
            let result = result.and_then(|s| std::fs::rename(&tmp, path).map(|_| s));
            if result.is_err() {
                let _ = std::fs::remove_file(&tmp);
            }
            result
        }
    }
    .map_err(|e| e.to_string())?;
    let mut json = summary_json(&summary, &ctx.model, output);
    if want_text {
        // The whole snapshot: built in memory for Copy, or read back from the file just written.
        let text = match output {
            None => String::from_utf8(text).map_err(|e| e.to_string())?,
            Some(path) => std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?,
        };
        json["text"] = json!(text);
    }
    Ok(json)
}

fn summary_json(s: &Summary, model: &Model, output: Option<&PathBuf>) -> Value {
    let mut heaviest: Vec<&(String, usize)> = s.file_tokens.iter().collect();
    heaviest.sort_by_key(|f| std::cmp::Reverse(f.1));
    heaviest.truncate(10);
    json!({
        "output": output.map(|p| p.display().to_string()),
        "files": s.files,
        "lines": s.lines,
        "bytes": s.bytes,
        "tokens": s.tokens,
        "exact": model.exact,
        "model": model.name,
        "contextWindow": model.context_window,
        "percent": model.percent(s.tokens),
        "heaviest": heaviest.iter().map(|(p, t)| json!({"path": p, "tokens": t})).collect::<Vec<_>>(),
        "fileTokens": s.file_tokens.iter().map(|(p, t)| (p.clone(), json!(t))).collect::<serde_json::Map<_, _>>(),
        "warnings": s.warnings.iter().map(|w| json!({"path": w.path, "message": w.message})).collect::<Vec<_>>(),
    })
}
