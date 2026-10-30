//! Command-line front end: flags -> one config layer, then print. No logic beyond formatting lives here.

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{ArgGroup, CommandFactory, Parser};
use snapshot_core::config::{Layer, load, parse, resolve, user_config_dir};
use snapshot_core::git::{GitMode, changed_files};
use snapshot_core::tokens::Model;
use snapshot_core::{Decision, Override, Summary, explain, generate, scan, select};

#[derive(Parser)]
#[command(name = "snapshot", version, about = "Pack a codebase into one text file for AI assistants")]
#[command(group(ArgGroup::new("git").args(["changed", "staged", "untracked", "since"])))]
struct Args {
    /// Project folder
    #[arg(default_value = ".")]
    path: PathBuf,
    /// Print what would be included and why the rest is excluded, instead of generating
    #[arg(long)]
    list: bool,
    /// Print the decision for one path, relative to PATH
    #[arg(long, value_name = "FILE")]
    explain: Option<String>,
    /// Write here instead of PATH/codebase_snapshot.<ext>
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,
    /// Write to stdout instead of a file
    #[arg(long, conflicts_with_all = ["output", "json"])]
    stdout: bool,
    /// Print the run summary as JSON on stdout
    #[arg(long)]
    json: bool,
    /// Output format [default: md]
    #[arg(short, long, value_name = "FMT", value_parser = ["md", "xml", "txt", "json"])]
    format: Option<String>,
    /// Model for token counts [default: gpt-4o]
    #[arg(short, long, value_name = "NAME")]
    model: Option<String>,
    /// Apply a profile from .snapshot.toml or the user config
    #[arg(long, value_name = "NAME")]
    profile: Option<String>,
    /// Only files git reports as changed (staged, unstaged, untracked)
    #[arg(long)]
    changed: bool,
    /// Only staged files
    #[arg(long)]
    staged: bool,
    /// Only untracked files
    #[arg(long)]
    untracked: bool,
    /// Only files changed since a commit, branch or tag (plus untracked)
    #[arg(long, value_name = "REF")]
    since: Option<String>,
    /// Markdown: add a "What changed" placeholder after each file
    #[arg(long)]
    what_changed: bool,
    /// Keep comments (stripped by default)
    #[arg(long)]
    keep_comments: bool,
    /// Also remove Python docstrings
    #[arg(long)]
    strip_docstrings: bool,
    /// Blank-line handling [default: collapse]
    #[arg(long, value_name = "MODE", value_parser = ["keep", "collapse", "remove"])]
    blank_lines: Option<String>,
    /// Keep trailing whitespace (stripped by default)
    #[arg(long)]
    keep_trailing_whitespace: bool,
    /// Prefix each line with its original line number
    #[arg(long)]
    line_numbers: bool,
    /// Leave out the folder tree at the top
    #[arg(long)]
    no_tree: bool,
    /// Skip files larger than this [default: 200]
    #[arg(long, value_name = "N")]
    max_size_kb: Option<u64>,
    /// Ignore --max-size-kb
    #[arg(long)]
    no_size_limit: bool,
    /// Skip files with this extension (no dot); repeatable
    #[arg(long, value_name = "EXT")]
    disable_ext: Vec<String>,
    /// Only include paths matching this glob; repeatable
    #[arg(long, value_name = "GLOB")]
    include: Vec<String>,
    /// Exclude paths matching this glob; repeatable, beats --include
    #[arg(long, value_name = "GLOB")]
    exclude: Vec<String>,
    /// Don't read .gitignore / .snapshotignore
    #[arg(long)]
    no_ignore_files: bool,
    /// Don't apply the built-in default ignores
    #[arg(long)]
    no_defaults: bool,
    /// Exclude dot-files and dot-folders
    #[arg(long)]
    no_hidden: bool,
    /// Set any config key, highest priority; TOML value, e.g. output.keep_comments=false or output.format="xml". Repeatable
    #[arg(long = "set", value_name = "KEY=VALUE")]
    set: Vec<String>,
    /// Print a shell completion script and exit
    #[arg(long, value_name = "SHELL")]
    completions: Option<clap_complete::Shell>,
}

fn main() -> ExitCode {
    match run(Args::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(1)
        }
    }
}

fn run(args: Args) -> Result<(), String> {
    if let Some(shell) = args.completions {
        clap_complete::generate(shell, &mut Args::command(), "snapshot", &mut io::stdout());
        return Ok(());
    }
    let (layer, warnings) = load(&args.path, user_config_dir().as_deref(), args.profile.as_deref())?;
    print_warnings(&warnings);
    let mut layer = layer.merge(cli_layer(&args));
    if !args.set.is_empty() {
        // Each KEY=VALUE is a TOML dotted-key line, so --set can also turn off what a config file turned on.
        let (set, warnings) = parse(&args.set.join("\n"), "--set")?;
        print_warnings(&warnings);
        layer = layer.merge(set);
    }
    let r = resolve(layer)?;
    let mut filters = r.filters;
    if let Some(mode) = git_mode(&args) {
        filters.only = Some(changed_files(&args.path, &mode)?);
    }
    let scan = scan(&args.path, &r.scan).map_err(|e| e.to_string())?;
    print_warnings(&scan.warnings);

    let generating = !args.list && args.explain.is_none();
    let output = (generating && !args.stdout).then(|| {
        args.output
            .clone()
            .unwrap_or_else(|| args.path.join(format!("codebase_snapshot.{}", r.options.format.extension())))
    });
    let mut overrides = r.overrides;
    if let Some(rel) = output.as_deref().and_then(|out| relative_to(&scan.root, out)) {
        overrides.insert(rel, Override::Exclude);
    }
    let decisions = select(&scan, &filters, &overrides).map_err(|e| e.to_string())?;
    if let Some(path) = &args.explain {
        return print_explain(&decisions, path);
    }
    if args.list {
        print_list(&decisions);
        return Ok(());
    }

    let io_err = |e: io::Error| e.to_string();
    // The file is created only now, after every check that can fail.
    let mut writer: BufWriter<Box<dyn Write>> = BufWriter::new(match &output {
        Some(path) => Box::new(File::create(path).map_err(|e| format!("{}: {e}", path.display()))?),
        None => Box::new(io::stdout().lock()),
    });
    let summary = generate(&scan, &decisions, &r.options, &r.model, &mut writer).map_err(io_err)?;
    writer.flush().map_err(io_err)?;
    print_warnings(&summary.warnings);
    if let Some(path) = &output {
        if args.json {
            println!("{}", json_summary(path, &summary, &r.model));
        } else {
            print_summary(path, &summary, &r.model);
        }
    }
    Ok(())
}

/// Flags as a config layer: an absent flag leaves its key unset so config files decide.
fn cli_layer(a: &Args) -> Layer {
    let some = |v: &Vec<String>| (!v.is_empty()).then(|| v.clone());
    let mut l = Layer::default();
    l.scan.use_ignore_files = a.no_ignore_files.then_some(false);
    l.scan.include_hidden = a.no_hidden.then_some(false);
    l.scan.default_ignores = a.no_defaults.then(Vec::new);
    l.filters.max_size_kb = if a.no_size_limit { Some(0) } else { a.max_size_kb };
    l.filters.disabled_extensions = some(&a.disable_ext);
    l.filters.include = some(&a.include);
    l.filters.exclude = some(&a.exclude);
    l.output.format = a.format.clone();
    l.output.model = a.model.clone();
    l.output.blank_lines = a.blank_lines.clone();
    l.output.keep_comments = a.keep_comments.then_some(true);
    l.output.strip_docstrings = a.strip_docstrings.then_some(true);
    l.output.keep_trailing_whitespace = a.keep_trailing_whitespace.then_some(true);
    l.output.line_numbers = a.line_numbers.then_some(true);
    l.output.what_changed = a.what_changed.then_some(true);
    l.output.tree = a.no_tree.then_some(false);
    l
}

fn git_mode(a: &Args) -> Option<GitMode> {
    match () {
        _ if a.changed => Some(GitMode::Changed),
        _ if a.staged => Some(GitMode::Staged),
        _ if a.untracked => Some(GitMode::Untracked),
        _ => a.since.clone().map(GitMode::Since),
    }
}

fn print_warnings(warnings: &[snapshot_core::Warning]) {
    for w in warnings {
        eprintln!("warning: {}: {}", w.path, w.message);
    }
}

fn heaviest(summary: &Summary) -> Vec<&(String, usize)> {
    let mut files: Vec<_> = summary.file_tokens.iter().collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.1)); // stable: ties keep output order
    files.truncate(5);
    files
}

fn print_summary(path: &std::path::Path, s: &Summary, model: &Model) {
    eprintln!("wrote {} ({} files, {} lines, {} bytes)", path.display(), s.files, s.lines, s.bytes);
    let (approx, kind) = if model.exact { ("", "exact") } else { ("~", "estimate") };
    eprintln!(
        "tokens: {approx}{} ({}, {kind}) = {:.1}% of {}",
        group(s.tokens as u64),
        model.name,
        model.percent(s.tokens),
        group(model.context_window)
    );
    eprintln!("heaviest:");
    for (file, tokens) in heaviest(s) {
        eprintln!("  {:>9}  {file}", group(*tokens as u64));
    }
}

fn json_summary(path: &std::path::Path, s: &Summary, model: &Model) -> serde_json::Value {
    serde_json::json!({
        "output": path.display().to_string(),
        "files": s.files,
        "lines": s.lines,
        "bytes": s.bytes,
        "tokens": s.tokens,
        "exact": model.exact,
        "model": model.name,
        "context_window": model.context_window,
        "percent": model.percent(s.tokens),
        "heaviest": heaviest(s).iter().map(|(p, t)| serde_json::json!({"path": p, "tokens": t})).collect::<Vec<_>>(),
        "warnings": s.warnings.iter().map(|w| serde_json::json!({"path": w.path, "message": w.message})).collect::<Vec<_>>(),
    })
}

/// 1234567 -> "1,234,567"
fn group(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `path` relative to `root` ('/'-separated) if it lies inside it. Compares canonical paths, so letter case
/// (Windows) and `..` segments (Unix) cannot hide the output file from its own input.
fn relative_to(root: &std::path::Path, path: &std::path::Path) -> Option<String> {
    let root = std::fs::canonicalize(root).ok()?;
    let path = std::fs::canonicalize(path).ok().or_else(|| {
        let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(std::path::Path::new("."));
        Some(std::fs::canonicalize(parent).ok()?.join(path.file_name()?))
    })?;
    Some(path.strip_prefix(root).ok()?.to_string_lossy().replace('\\', "/"))
}

fn print_list(decisions: &[Decision]) {
    let (mut included, mut excluded) = (0, 0);
    // Included folders are implied by their files; excluded folders stand for everything inside.
    for d in decisions.iter().filter(|d| !d.entry.is_dir || !d.included) {
        let slash = if d.entry.is_dir { "/" } else { "" };
        let why = d.why();
        let why = if why.is_empty() { why } else { format!("  {why}") };
        println!("{}  {}{slash}{why}", status(d), d.entry.path);
        if d.included { included += 1 } else { excluded += 1 }
    }
    println!("\n{included} included, {excluded} excluded");
}

fn print_explain(decisions: &[Decision], path: &str) -> Result<(), String> {
    let d = explain(decisions, path).ok_or_else(|| format!("{path} is not in the scan"))?;
    let path = path.replace('\\', "/");
    let path = path.trim_end_matches('/');
    if d.entry.path == path {
        match d.why() {
            why if why.is_empty() => println!("{path}: {}", status(d)),
            why => println!("{path}: {}: {why}", status(d)),
        }
    } else {
        println!("{path}: excluded: inside {}/, {}", d.entry.path, d.why());
    }
    Ok(())
}

fn status(d: &Decision) -> &'static str {
    if d.included { "included" } else { "excluded" }
}

