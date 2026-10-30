//! Command-line front end: flags -> core options, then print. No logic beyond formatting lives here.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use snapshot_core::{Decision, Filters, Overrides, ScanOptions, explain, scan, select};

#[derive(Parser)]
#[command(name = "snapshot", version, about = "Pack a codebase into one text file for AI assistants")]
struct Args {
    /// Project folder
    #[arg(default_value = ".")]
    path: PathBuf,
    /// Print what would be included and why the rest is excluded (the default action for now)
    #[arg(long)]
    list: bool,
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
    };
    let scan = scan(&args.path, &opts).map_err(|e| format!("{}: {e}", args.path.display()))?;
    for w in &scan.warnings {
        eprintln!("warning: {}: {}", w.path, w.message);
    }
    // shortcut: no user overrides from the CLI yet, Phase 3 loads them from .snapshot.toml
    let overrides = Overrides::new();
    let decisions = select(&scan, &filters, &overrides).map_err(|e| e.to_string())?;
    match &args.explain {
        Some(path) => print_explain(&decisions, path),
        None => {
            print_list(&decisions);
            Ok(())
        }
    }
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
