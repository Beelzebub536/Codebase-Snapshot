//! Request handlers. Selection is recomputed per request from the cached scan, so it never goes stale.

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{Value, json};
use snapshot_core::config::{Layer, load, resolve, user_config_dir};
use snapshot_core::git::{GitMode, changed_files};
use snapshot_core::tokens::Model;
use snapshot_core::{Filters, Options, Override, Overrides, Scan, ScanOptions, explain, scan, select};

use crate::{Error, Out, PROTOCOL_VERSION};

#[derive(Default)]
pub struct State {
    initialized: bool,
    /// One scan per (absolute root, scan options). `refresh` drops a root's scans.
    scans: Vec<(PathBuf, ScanOptions, Arc<Scan>)>,
}

/// Everything a request needs, after config files, the settings layer and overrides are merged.
struct Ctx {
    scan: Arc<Scan>,
    filters: Filters,
    overrides: Overrides,
    #[allow(dead_code)] // used by count/generate
    options: Options,
    #[allow(dead_code)]
    model: Model,
}

impl State {
    /// `None` = the reply is sent later by a worker thread.
    pub fn handle(&mut self, method: &str, p: &Value, _id: Option<&Value>, _out: &Out) -> Option<Result<Value, Error>> {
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

        // (included files, all files) below every folder.
        let mut stats: HashMap<&str, (usize, usize)> = HashMap::new();
        for d in decisions.iter().filter(|d| !d.entry.is_dir) {
            let path = d.entry.path.as_str();
            for (slash, _) in path.match_indices('/') {
                let s = stats.entry(&path[..slash]).or_default();
                s.0 += usize::from(d.included);
                s.1 += 1;
            }
        }
        let nodes: Vec<Value> = decisions
            .iter()
            .filter(|d| parent(&d.entry.path) == dir)
            .map(|d| {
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
                })
            })
            .collect();
        Ok(Value::Array(nodes))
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

    fn prepare(&mut self, p: &Value) -> Result<Ctx, Error> {
        let root = absolute(str_param(p, "root")?)?;
        let settings = p.get("settings").cloned().unwrap_or_else(|| json!({}));
        let layer: Layer = match settings.get("layer") {
            Some(l) => serde_json::from_value(l.clone()).map_err(|e| format!("settings.layer: {e}"))?,
            None => Layer::default(),
        };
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
        let scan = self.scan(root, &r.scan)?;
        Ok(Ctx { scan, filters, overrides, options: r.options, model: r.model })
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

fn str_param<'a>(p: &'a Value, key: &str) -> Result<&'a str, Error> {
    p.get(key).and_then(Value::as_str).ok_or_else(|| Error::new(-32602, format!("missing string parameter `{key}`")))
}

fn absolute(root: &str) -> Result<PathBuf, Error> {
    std::path::absolute(root).map_err(|e| Error::from(format!("{root}: {e}")))
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}
