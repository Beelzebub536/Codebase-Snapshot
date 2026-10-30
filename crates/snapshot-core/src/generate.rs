//! Read, decode, transform, render and count each file in parallel per chunk, then write in order.

use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};

use rayon::prelude::*;

use crate::decode::decode;
use crate::render::{Format, WHAT_CHANGED, separator, tree_text, write_file, write_footer, write_header};
use crate::tokens::Model;
use crate::transform::{TransformOptions, transform};
use crate::{Decision, Scan, Warning};

/// Files processed at once: bounds memory to one chunk (at most ~100 MB at the 200 KB default limit).
const CHUNK: usize = 512;

#[derive(Debug, Clone)]
pub struct Options {
    pub transform: TransformOptions,
    pub format: Format,
    pub tree: bool,
    /// Markdown only: a "What changed" placeholder after each file.
    pub what_changed: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { transform: TransformOptions::default(), format: Format::Markdown, tree: true, what_changed: false }
    }
}

#[derive(Debug, Default)]
pub struct Summary {
    pub files: usize,
    /// Lines of file content written.
    pub lines: usize,
    /// Bytes written in total.
    pub bytes: u64,
    /// Whole output, counted per block (header, each file, separators, footer) and summed.
    pub tokens: usize,
    /// (path, tokens of that file's block), in output order.
    pub file_tokens: Vec<(String, usize)>,
    pub warnings: Vec<Warning>,
}

/// Lets a front end cancel a run and follow its progress.
#[derive(Default)]
pub struct Control {
    /// Checked before each chunk; the run then fails with `ErrorKind::Interrupted`.
    pub cancel: AtomicBool,
    /// Called with (files done, files total) after each chunk.
    #[allow(clippy::type_complexity)]
    pub progress: Option<Box<dyn Fn(usize, usize) + Send + Sync>>,
}

/// One file, ready to write.
struct Block {
    bytes: Vec<u8>,
    lines: usize,
    tokens: usize,
}

/// Writes every included file in decision order. Unreadable files become warnings and are skipped.
pub fn generate(
    scan: &Scan,
    decisions: &[Decision],
    opts: &Options,
    model: &Model,
    out: &mut dyn Write,
) -> io::Result<Summary> {
    generate_with(scan, decisions, opts, model, out, &Control::default())
}

/// `generate` with cancellation and progress.
pub fn generate_with(
    scan: &Scan,
    decisions: &[Decision],
    opts: &Options,
    model: &Model,
    out: &mut dyn Write,
    control: &Control,
) -> io::Result<Summary> {
    let mut summary = Summary::default();

    let root_name = scan.root.file_name().map_or_else(|| ".".into(), |n| n.to_string_lossy().into_owned());
    let tree = opts.tree.then(|| tree_text(&root_name, decisions));
    let mut header = Vec::new();
    write_header(&mut header, opts.format, tree.as_deref())?;
    emit(out, &header, model, &mut summary)?;

    let files: Vec<&Decision> = decisions.iter().filter(|d| d.included && !d.entry.is_dir).collect();
    let mut processed = 0;
    for chunk in files.chunks(CHUNK) {
        if control.cancel.load(Ordering::Relaxed) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
        }
        let done: Vec<(Option<Block>, Vec<Warning>)> = chunk.par_iter().map(|d| block(scan, d, opts, model)).collect();
        for (d, (block, warnings)) in chunk.iter().zip(done) {
            summary.warnings.extend(warnings);
            let Some(block) = block else { continue };
            if summary.files > 0 {
                emit(out, separator(opts.format), model, &mut summary)?;
            }
            out.write_all(&block.bytes)?;
            summary.bytes += block.bytes.len() as u64;
            summary.tokens += block.tokens;
            summary.files += 1;
            summary.lines += block.lines;
            summary.file_tokens.push((d.entry.path.clone(), block.tokens));
        }
        processed += chunk.len();
        if let Some(progress) = &control.progress {
            progress(processed, files.len());
        }
    }

    let mut footer = Vec::new();
    write_footer(&mut footer, opts.format)?;
    emit(out, &footer, model, &mut summary)?;
    Ok(summary)
}

/// Read, decode, transform, render and count one file. `None` = could not be read.
fn block(scan: &Scan, d: &Decision, opts: &Options, model: &Model) -> (Option<Block>, Vec<Warning>) {
    let path = &d.entry.path;
    let warn = |message: String| Warning { path: path.clone(), message };
    let raw = match std::fs::read(scan.root.join(path)) {
        Ok(b) => b,
        Err(e) => return (None, vec![warn(e.to_string())]),
    };
    let mut warnings = Vec::new();
    let (text, decode_warning) = decode(&raw);
    warnings.extend(decode_warning.map(|m| warn(m.to_string())));
    let (content, strip_warning) = transform(&text, d.entry.language, &opts.transform);
    warnings.extend(strip_warning.map(warn));

    let mut bytes = Vec::with_capacity(content.len() + 64);
    write_file(&mut bytes, opts.format, path, d.entry.language, &content).expect("writing to a Vec cannot fail");
    if opts.what_changed && opts.format == Format::Markdown {
        bytes.extend_from_slice(WHAT_CHANGED.as_bytes());
    }
    let tokens = model.count(std::str::from_utf8(&bytes).expect("rendered from str"));
    (Some(Block { lines: content.lines().count(), tokens, bytes }), warnings)
}

fn emit(out: &mut dyn Write, bytes: &[u8], model: &Model, summary: &mut Summary) -> io::Result<()> {
    out.write_all(bytes)?;
    summary.bytes += bytes.len() as u64;
    summary.tokens += model.count(std::str::from_utf8(bytes).expect("rendered from str"));
    Ok(())
}
