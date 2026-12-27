//! `.snapshot.toml`, the per-user config and profiles, merged in precedence order:
//! built-in defaults < user config < project config < profile < CLI layer. Every field is optional.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::defaults::DEFAULT_IGNORES;
use crate::render::Format;
use crate::tokens::{DEFAULT_MODEL, Model, ModelSpec, model};
use crate::transform::{BlankLines, TransformOptions};
use crate::{Filters, Options, Override, Overrides, ScanOptions, Warning};

pub const PROJECT_FILE: &str = ".snapshot.toml";
const VERSION: u32 = 1;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Layer {
    pub version: Option<u32>,
    pub scan: ScanLayer,
    pub filters: FilterLayer,
    pub output: OutputLayer,
    pub overrides: OverrideLayer,
    pub models: BTreeMap<String, ModelSpec>,
    pub profiles: BTreeMap<String, Layer>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ScanLayer {
    pub use_ignore_files: Option<bool>,
    pub include_hidden: Option<bool>,
    /// Gitignore-syntax lines; replaces the built-in list.
    pub default_ignores: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct FilterLayer {
    /// 0 = no limit.
    pub max_size_kb: Option<u64>,
    pub disabled_extensions: Option<Vec<String>>,
    pub include: Option<Vec<String>>,
    pub exclude: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct OutputLayer {
    pub format: Option<String>,
    pub keep_comments: Option<bool>,
    pub strip_docstrings: Option<bool>,
    pub blank_lines: Option<String>,
    pub keep_trailing_whitespace: Option<bool>,
    pub line_numbers: Option<bool>,
    pub tree: Option<bool>,
    pub what_changed: Option<bool>,
    pub model: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct OverrideLayer {
    pub include: Option<Vec<String>>,
    pub exclude: Option<Vec<String>>,
}

impl Layer {
    /// Field by field, `higher` wins. Lists replace; `models` and `profiles` merge by name.
    pub fn merge(mut self, higher: Layer) -> Layer {
        let (s, h) = (&mut self.scan, higher.scan);
        s.use_ignore_files = h.use_ignore_files.or(s.use_ignore_files);
        s.include_hidden = h.include_hidden.or(s.include_hidden);
        s.default_ignores = h.default_ignores.or(s.default_ignores.take());

        let (f, h) = (&mut self.filters, higher.filters);
        f.max_size_kb = h.max_size_kb.or(f.max_size_kb);
        f.disabled_extensions = h.disabled_extensions.or(f.disabled_extensions.take());
        f.include = h.include.or(f.include.take());
        f.exclude = h.exclude.or(f.exclude.take());

        let (o, h) = (&mut self.output, higher.output);
        o.format = h.format.or(o.format.take());
        o.keep_comments = h.keep_comments.or(o.keep_comments);
        o.strip_docstrings = h.strip_docstrings.or(o.strip_docstrings);
        o.blank_lines = h.blank_lines.or(o.blank_lines.take());
        o.keep_trailing_whitespace = h.keep_trailing_whitespace.or(o.keep_trailing_whitespace);
        o.line_numbers = h.line_numbers.or(o.line_numbers);
        o.tree = h.tree.or(o.tree);
        o.what_changed = h.what_changed.or(o.what_changed);
        o.model = h.model.or(o.model.take());

        let (v, h) = (&mut self.overrides, higher.overrides);
        v.include = h.include.or(v.include.take());
        v.exclude = h.exclude.or(v.exclude.take());

        self.version = higher.version.or(self.version);
        self.models.extend(higher.models);
        self.profiles.extend(higher.profiles);
        self
    }
}

/// Parse one file. Unknown keys become warnings; a bad type or version is an error naming `file`.
pub fn parse(text: &str, file: &str) -> Result<(Layer, Vec<Warning>), String> {
    let mut warnings = Vec::new();
    let de = toml::Deserializer::parse(text).map_err(|e| format!("{file}: {e}"))?;
    let layer: Layer = serde_ignored::deserialize(de, |path| {
        warnings.push(Warning { path: file.to_string(), message: format!("unknown key `{path}`") })
    })
    .map_err(|e| format!("{file}: {e}"))?;
    if let Some(v) = layer.version.filter(|&v| v != VERSION) {
        return Err(format!("{file}: unsupported config version {v} (this snapshot supports {VERSION})"));
    }
    Ok((layer, warnings))
}

/// `SNAPSHOT_CONFIG_DIR`, else the platform config folder + `snapshot`.
pub fn user_config_dir() -> Option<PathBuf> {
    std::env::var_os("SNAPSHOT_CONFIG_DIR").map(PathBuf::from).or_else(|| Some(dirs::config_dir()?.join("snapshot")))
}

/// User config (from `user_dir`) + project `.snapshot.toml` (in `root`), each optional, then `profile` applied.
pub fn load(root: &Path, user_dir: Option<&Path>, profile: Option<&str>) -> Result<(Layer, Vec<Warning>), String> {
    if root.exists() && !root.is_dir() {
        return Err(format!("{} is a file; choose the project folder", root.display()));
    }
    let mut warnings = Vec::new();
    let mut merged = Layer::default();
    for path in [user_dir.map(|d| d.join("config.toml")), Some(root.join(PROJECT_FILE))].into_iter().flatten() {
        // Missing is fine; unreadable (permissions, UTF-16 from Notepad) must not be silently ignored.
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("{}: {e} (config files must be UTF-8)", path.display())),
        };
        let (layer, w) = parse(&text, &path.display().to_string())?;
        warnings.extend(w);
        merged = merged.merge(layer);
    }
    if let Some(name) = profile {
        let p = merged.profiles.get(name).cloned().ok_or_else(|| {
            let known: Vec<&str> = merged.profiles.keys().map(String::as_str).collect();
            format!("unknown profile `{name}`; known profiles: {}", if known.is_empty() { "none".into() } else { known.join(", ") })
        })?;
        merged = merged.merge(p);
    }
    Ok((merged, warnings))
}

/// Everything the pipeline needs, from one merged layer.
#[derive(Debug)]
pub struct Resolved {
    pub scan: ScanOptions,
    pub filters: Filters,
    pub options: Options,
    pub overrides: Overrides,
    pub model: Model,
}

pub fn resolve(layer: Layer) -> Result<Resolved, String> {
    let (s, f, o, v) = (layer.scan, layer.filters, layer.output, layer.overrides);
    let scan = ScanOptions {
        use_ignore_files: s.use_ignore_files.unwrap_or(true),
        include_hidden: s.include_hidden.unwrap_or(true),
        default_ignores: s.default_ignores.map_or_else(|| DEFAULT_IGNORES.to_string(), |lines| lines.join("\n")),
    };
    let filters = Filters {
        max_size: match f.max_size_kb {
            Some(0) => None,
            Some(kb) => Some(kb * 1024),
            None => Filters::default().max_size,
        },
        disabled_extensions: f.disabled_extensions.unwrap_or_default().into_iter().collect(),
        include_globs: f.include.unwrap_or_default(),
        exclude_globs: f.exclude.unwrap_or_default(),
        only: None,
    };
    let format = match o.format.as_deref().unwrap_or("md") {
        "md" => Format::Markdown,
        "xml" => Format::Xml,
        "txt" => Format::Text,
        "json" => Format::Json,
        other => return Err(format!("output.format: `{other}`; expected md, xml, txt or json")),
    };
    let blank_lines = match o.blank_lines.as_deref().unwrap_or("collapse") {
        "keep" => BlankLines::Keep,
        "collapse" => BlankLines::Collapse,
        "remove" => BlankLines::Remove,
        other => return Err(format!("output.blank_lines: `{other}`; expected keep, collapse or remove")),
    };
    let options = Options {
        transform: TransformOptions {
            strip_comments: !o.keep_comments.unwrap_or(false),
            strip_docstrings: o.strip_docstrings.unwrap_or(false),
            blank_lines,
            strip_trailing_whitespace: !o.keep_trailing_whitespace.unwrap_or(false),
            line_numbers: o.line_numbers.unwrap_or(false),
        },
        format,
        tree: o.tree.unwrap_or(true),
        what_changed: o.what_changed.unwrap_or(false),
    };
    // Exclude is inserted last so it wins when a path is listed in both.
    let mut overrides = Overrides::new();
    overrides.extend(v.include.unwrap_or_default().into_iter().map(|p| (p, Override::Include)));
    overrides.extend(v.exclude.unwrap_or_default().into_iter().map(|p| (p, Override::Exclude)));
    let model = model(o.model.as_deref().unwrap_or(DEFAULT_MODEL), &layer.models)?;
    Ok(Resolved { scan, filters, options, overrides, model })
}
