//! decode -> transform in parallel per chunk, then render and write in order.

use std::io::{self, Write};

use rayon::prelude::*;

use crate::decode::decode;
use crate::render::{Format, tree_text, write_file, write_footer, write_header};
use crate::transform::{TransformOptions, transform};
use crate::{Decision, Scan, Warning};

/// Files transformed at once: bounds memory to one chunk (at most ~100 MB at the 200 KB default limit).
const CHUNK: usize = 512;

#[derive(Debug, Clone)]
pub struct Options {
    pub transform: TransformOptions,
    pub format: Format,
    pub tree: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { transform: TransformOptions::default(), format: Format::Markdown, tree: true }
    }
}

#[derive(Debug, Default)]
pub struct Summary {
    pub files: usize,
    /// Lines of file content written.
    pub lines: usize,
    /// Bytes written in total.
    pub bytes: u64,
    pub warnings: Vec<Warning>,
}

/// Writes every included file in decision order. Unreadable files become warnings and are skipped.
pub fn generate(scan: &Scan, decisions: &[Decision], opts: &Options, out: &mut dyn Write) -> io::Result<Summary> {
    let mut summary = Summary::default();
    let mut buf = Vec::new();

    let root_name = scan.root.file_name().map_or_else(|| ".".into(), |n| n.to_string_lossy().into_owned());
    let tree = opts.tree.then(|| tree_text(&root_name, decisions));
    write_header(&mut buf, opts.format, tree.as_deref())?;
    flush(&mut buf, out, &mut summary)?;

    let files: Vec<&Decision> = decisions.iter().filter(|d| d.included && !d.entry.is_dir).collect();
    for chunk in files.chunks(CHUNK) {
        let done: Vec<(Option<String>, Vec<Warning>)> = chunk.par_iter().map(|d| load(scan, d, opts)).collect();
        for (d, (content, warnings)) in chunk.iter().zip(done) {
            summary.warnings.extend(warnings);
            let Some(content) = content else { continue };
            write_file(&mut buf, opts.format, &d.entry.path, d.entry.language, &content, summary.files == 0)?;
            summary.files += 1;
            summary.lines += content.lines().count();
            flush(&mut buf, out, &mut summary)?;
        }
    }

    write_footer(&mut buf, opts.format)?;
    flush(&mut buf, out, &mut summary)?;
    Ok(summary)
}

/// Read, decode and transform one file. `None` content = could not be read.
fn load(scan: &Scan, d: &Decision, opts: &Options) -> (Option<String>, Vec<Warning>) {
    let path = &d.entry.path;
    let warn = |message: String| Warning { path: path.clone(), message };
    let bytes = match std::fs::read(scan.root.join(path)) {
        Ok(b) => b,
        Err(e) => return (None, vec![warn(e.to_string())]),
    };
    let mut warnings = Vec::new();
    let (text, decode_warning) = decode(&bytes);
    warnings.extend(decode_warning.map(|m| warn(m.to_string())));
    let (content, strip_warning) = transform(&text, d.entry.language, &opts.transform);
    warnings.extend(strip_warning.map(warn));
    (Some(content), warnings)
}

fn flush(buf: &mut Vec<u8>, out: &mut dyn Write, summary: &mut Summary) -> io::Result<()> {
    out.write_all(buf)?;
    summary.bytes += buf.len() as u64;
    buf.clear();
    Ok(())
}
