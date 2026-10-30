//! Command-line front end: flags -> core options, then print. No logic beyond formatting lives here.

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use snapshot_core::render::Format;
use snapshot_core::transform::{BlankLines, TransformOptions};
use snapshot_core::{Decision, Filters, Options, Override, Overrides, ScanOptions, explain, generate, scan, select};

#[derive(Parser)]
#[command(name = "snapshot", version, about = "Pack a codebase into one text file for AI assistants")]
struct Args {
    /// Project folder
    #[arg(default_value = ".")]
    path: PathBuf,
    /// Print what would be included and why the rest is excluded, instead of generating
    #[arg(long)]
    list: bool,
    /// Write here instead of PATH/codebase_snapshot.<ext>
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,
    /// Write to stdout instead of a file
    #[arg(long, conflicts_with = "output")]
    stdout: bool,
    /// Output format
    #[arg(short, long, value_name = "FMT", default_value = "md", value_parser = ["md", "xml", "txt", "json"])]
    format: String,
    /// Keep comments (stripped by default)
    #[arg(long)]
    keep_comments: bool,
    /// Also remove Python docstrings
    #[arg(long)]
    strip_docstrings: bool,
    /// Blank-line handling
    #[arg(long, value_name = "MODE", default_value = "collapse", value_parser = ["keep", "collapse", "remove"])]
    blank_lines: String,
    /// Keep trailing whitespace (stripped by default)
    #[arg(long)]
    keep_trailing_whitespace: bool,
    /// Prefix each line with its original line number
    #[arg(long)]
    line_numbers: bool,
    /// Leave out the folder tree at the top
    #[arg(long)]
    no_tree: bool,
    /// Print the decision for one path, relative to PATH
    #[arg(long, value_name = "FILE")]
    explain: Option<String>,
    /// Skip files larger than this
    #[arg(long, value_name = "N", default_value_t = 200)]
    max_size_kb: u64,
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
    let opts = ScanOptions {
        use_ignore_files: !args.no_ignore_files,
        include_hidden: !args.no_hidden,
        default_ignores: if args.no_defaults { String::new() } else { ScanOptions::default().default_ignores },
    };
    let filters = Filters {
        max_size: (!args.no_size_limit).then_some(args.max_size_kb * 1024),
        disabled_extensions: args.disable_ext.into_iter().collect(),
        include_globs: args.include,
        exclude_globs: args.exclude,
        only: None,
    };
    let scan = scan(&args.path, &opts).map_err(|e| format!("{}: {e}", args.path.display()))?;
    for w in &scan.warnings {
        eprintln!("warning: {}: {}", w.path, w.message);
    }
    let format = match args.format.as_str() {
        "xml" => Format::Xml,
        "txt" => Format::Text,
        "json" => Format::Json,
        _ => Format::Markdown,
    };
    let generating = !args.list && args.explain.is_none();
    let output = (generating && !args.stdout).then(|| {
        args.output.clone().unwrap_or_else(|| args.path.join(format!("codebase_snapshot.{}", format.extension())))
    });

    // shortcut: no user overrides from the CLI yet besides our own output file, Phase 3 loads them from .snapshot.toml
    let mut overrides = Overrides::new();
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

    let opts = Options {
        transform: TransformOptions {
            strip_comments: !args.keep_comments,
            strip_docstrings: args.strip_docstrings,
            blank_lines: match args.blank_lines.as_str() {
                "keep" => BlankLines::Keep,
                "remove" => BlankLines::Remove,
                _ => BlankLines::Collapse,
            },
            strip_trailing_whitespace: !args.keep_trailing_whitespace,
            line_numbers: args.line_numbers,
        },
        format,
        tree: !args.no_tree,
        what_changed: false,
    };
    let io_err = |e: io::Error| e.to_string();
    // The file is created only now, after every check that can fail.
    let mut writer: BufWriter<Box<dyn Write>> = BufWriter::new(match &output {
        Some(path) => Box::new(File::create(path).map_err(|e| format!("{}: {e}", path.display()))?),
        None => Box::new(io::stdout().lock()),
    });
    let model = snapshot_core::tokens::model(snapshot_core::tokens::DEFAULT_MODEL, &Default::default())?;
    let summary = generate(&scan, &decisions, &opts, &model, &mut writer).map_err(io_err)?;
    writer.flush().map_err(io_err)?;
    for w in &summary.warnings {
        eprintln!("warning: {}: {}", w.path, w.message);
    }
    if let Some(path) = &output {
        eprintln!("wrote {} ({} files, {} lines, {} bytes)", path.display(), summary.files, summary.lines, summary.bytes);
    }
    Ok(())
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
        let why = why(d);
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
        match why(d) {
            why if why.is_empty() => println!("{path}: {}", status(d)),
            why => println!("{path}: {}: {why}", status(d)),
        }
    } else {
        println!("{path}: excluded: inside {}/, {}", d.entry.path, why(d));
    }
    Ok(())
}

fn status(d: &Decision) -> &'static str {
    if d.included { "included" } else { "excluded" }
}

fn why(d: &Decision) -> String {
    match (d.overridden_by, &d.rule) {
        (Some(key), Some(rule)) => format!("user override on {key} (rule: {rule})"),
        (Some(key), None) => format!("user override on {key}"),
        (None, Some(rule)) => rule.to_string(),
        (None, None) => String::new(),
    }
}
