# Phase 1 Implementation Plan: scan and select

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `snapshot --list <dir>` prints every file that would go into a snapshot and, for every excluded file or folder, the exact rule that excluded it; `snapshot --explain <file>` shows the decision for one path.

**Architecture:** `snapshot-core` gets three stages: **scan** walks the folder once, honoring ignore files and pruning ignored folders (it never enters `node_modules`), and records facts per entry; **classify** sniffs binary content and detects language; **select** applies the cheap filters (size, extension, globs) and user overrides to those facts, on demand, so toggling a filter never needs a rescan and can never get "stuck" (the v3.2 checkbox bug). The CLI is a thin printer over `select`.

**Tech Stack:** Rust 2024; `walkdir` (sorted traversal), `ignore` (its `gitignore` matcher only), `globset`, `rayon` (parallel sniffing), `clap` (CLI), `tempfile` (tests). Git 2.x for the differential test.

**Spec:** [docs/spec.md](../spec.md) (sections 4.3 stages 1-3, 4.4, 5.1, 5.2, 9.2-9.4) plus [docs/decisions.md](../decisions.md), which overrides the spec where they differ.

## Where we are (read this first)

| Phase | What | Status |
|---|---|---|
| 0 | Toolchain, workspace skeleton, first commit | done (`4aee55f`) |
| **1** | **Scan, ignore rules, classify, select, `--list` / `--explain`** | **this plan** |
| 2 | Transform + render + write: comment stripping (tree-sitter), whitespace, line numbers, 4 output formats, streaming writer | next |
| 3 | Tokens, git changed-files mode, `.snapshot.toml` + profiles | |
| 4 | `snapshot-server` (JSON-RPC) + VS Code extension | |
| later | Python library, desktop app | |

Why this order: every product is a thin layer over the core, so the core has to be right first. Phase 1 is the part v3.2 got most wrong (ignore rules, dot-files, checkboxes that did nothing), so it comes first and is tested hardest.

## Global Constraints

- Paths in all public types are relative to the scan root, `/`-separated, never starting with `/` (e.g. `src/main.rs`). Directories in output get a trailing `/`.
- Output order is deterministic: entries sorted by file name at each level (walkdir `sort_by_file_name`), depth-first.
- Never crash on user data: unreadable entries become a `Warning` and the scan continues. Only an unusable root is an error.
- No shell string building; external processes (only `git`, only in tests this phase) use argument arrays.
- Pattern matching is case-insensitive on Windows, case-sensitive elsewhere (`cfg!(windows)`).
- Default max file size: 200 KB (`200 * 1024` bytes, same as v3.2). A file of exactly the limit is included; one byte over is excluded.
- Binary sniff: read at most the first 8000 bytes (git's heuristic). Binary = contains a NUL byte, unless the file starts with a UTF-16 BOM (`FF FE` or `FE FF`).
- Ignore precedence, highest first: user override > all `.snapshotignore` files (deepest folder first) > all `.gitignore` files (deepest first) > built-in default ignores. Within one file, the last matching line wins (git rule). A `!pattern` match means "not ignored" and stops the search.
- An ignored folder is not entered; it appears as one entry with its reason. Files inside it cannot be re-included in Phase 1 (deferred, see end).
- Dot-files are included by default (`.github/`, `.env.example` must appear); `--no-hidden` turns them off.
- Symlinks are never followed; they appear as excluded with reason `symlink`.
- Code style: follow [CLAUDE.md](../../CLAUDE.md) (ponytail guidelines: smallest complete change, no speculative code, test non-trivial logic).

## Review Focus

1. **Folder that can't be read mid-scan** (permission denied): expect a warning naming the folder and every other file still listed. Test in Task 3 (`unreadable_dir_becomes_warning`, unix only).
2. **Root path is a file or doesn't exist**: expect a one-line error and exit code 1, no panic. Test in Task 5 (`bad_root_exits_1`).
3. **Ignore file written on Windows** (CRLF endings, trailing spaces, an invalid glob line): expect patterns to work and the bad line to become a warning. Test in Task 2 (`crlf_and_bad_lines`).
4. **UTF-16 text file** (contains NULs): expect text, not binary. Test in Task 1 (`utf16_with_bom_is_text`).
5. **Symlink loop**: expect no hang, the link listed as `symlink`. Test in Task 3 (`symlink_not_followed`, unix only).

---

## File structure

```
crates/snapshot-core/
  Cargo.toml                 + walkdir, ignore, globset, rayon; dev: tempfile
  src/lib.rs                 module list + re-exports
  src/reason.rs              Reason enum + Display (shared by every stage and every UI)
  src/classify.rs            is_binary(), language_for()
  src/defaults.rs            DEFAULT_IGNORES (gitignore syntax)
  src/ignore_rules.rs        IgnoreStack: defaults + per-folder ignore files, precedence
  src/scan.rs                scan(): walk, prune, hidden, symlinks, warnings, parallel sniff
  src/select.rs              Filters, Overrides, select(), explain()
  tests/common/mod.rs        fixture() helper
  tests/scan.rs  tests/select.rs  tests/git_differential.rs
crates/snapshot-cli/
  Cargo.toml                 + clap
  src/main.rs                flags -> ScanOptions/Filters, print list or explanation
  tests/cli.rs
docs/benchmarks.md           Phase 1 baseline numbers
```

Shared test helper (Task 2 creates it, later tasks reuse it):

```rust
// tests/common/mod.rs
/// Creates a temp dir. Entries ending in '/' become folders; others become files with the given contents.
pub fn fixture(entries: &[(&str, &[u8])]) -> tempfile::TempDir
```

---

### Task 1: Reason type and classification

**Files:**
- Create: `crates/snapshot-core/src/reason.rs`, `crates/snapshot-core/src/classify.rs`
- Modify: `crates/snapshot-core/src/lib.rs` (add `pub mod reason; pub mod classify;`, re-export `Reason` and `Warning`; delete the placeholder test, keep `VERSION`)

**Interfaces:**
- Produces:
  ```rust
  #[derive(Debug, Clone, PartialEq, Eq)]
  pub enum Reason {
      DefaultIgnore { pattern: String },
      IgnoreFile { file: String, pattern: String }, // file = ".gitignore" or "src/.snapshotignore"
      Hidden,
      Symlink,
      Unreadable,
      Binary,
      TooLarge { size: u64, limit: u64 },
      Extension { ext: String },
      ExcludeGlob { pattern: String },
      NotInIncludeGlobs,
  }
  impl std::fmt::Display for Reason
  #[derive(Debug, Clone)]
  pub struct Warning { pub path: String, pub message: String } // also in reason.rs: every stage reports warnings
  pub fn is_binary(head: &[u8]) -> bool
  pub fn language_for(path: &str) -> Option<&'static str>
  ```

- [ ] **Step 1: Write the failing tests** (in `classify.rs` `#[cfg(test)]` and `reason.rs`)

```rust
#[test] fn nul_byte_is_binary() { assert!(is_binary(b"PNG\x00\x01")); }
#[test] fn plain_text_is_not_binary() { assert!(!is_binary(b"fn main() {}\n")); }
#[test] fn empty_is_not_binary() { assert!(!is_binary(b"")); }
#[test] fn utf16_with_bom_is_text() { assert!(!is_binary(b"\xFF\xFEa\x00b\x00")); assert!(!is_binary(b"\xFE\xFF\x00a")); }
#[test] fn languages() {
    assert_eq!(language_for("src/a.test.js"), Some("javascript"));
    assert_eq!(language_for("X.TSX"), Some("tsx"));
    assert_eq!(language_for("lib.h"), Some("cpp"));
    assert_eq!(language_for("Makefile"), None);
    assert_eq!(language_for("notes.txt"), None);
}
#[test] fn reason_display() {
    assert_eq!(Reason::IgnoreFile { file: "src/.gitignore".into(), pattern: "*.log".into() }.to_string(),
               "ignored by src/.gitignore (`*.log`)");
    assert_eq!(Reason::TooLarge { size: 300_000, limit: 204_800 }.to_string(), "too large (300000 > 204800 bytes)");
    assert_eq!(Reason::DefaultIgnore { pattern: "node_modules/".into() }.to_string(), "default ignore (`node_modules/`)");
}
```

- [ ] **Step 2: Run** `cargo test -p snapshot-core`. Expected: compile errors (items not defined).

- [ ] **Step 3: Implement.** `is_binary`: per Global Constraints (caller passes at most 8000 bytes). `language_for`: lowercase extension of the last path component, matched against: py; js mjs cjs jsx → javascript; ts mts cts → typescript; tsx; c; h cpp cc cxx hpp hh hxx → cpp; go; rs → rust; java; cs → csharp; css; html htm; sh bash → bash; rb → ruby; php; kt kts → kotlin; swift. These ids are the tree-sitter grammar names Phase 2 will look up. Display strings for the other variants: `hidden`, `symlink`, `unreadable`, `binary`, `extension .{ext} is off`, `excluded by --exclude (`{pattern}`)`, `not matched by any --include`.

- [ ] **Step 4: Run** `cargo test -p snapshot-core`. Expected: all pass.

- [ ] **Step 5: Commit** `feat(core): Reason type, binary sniffing, language detection`

---

### Task 2: Ignore rules (defaults + nested ignore files)

**Files:**
- Create: `crates/snapshot-core/src/defaults.rs`, `crates/snapshot-core/src/ignore_rules.rs`, `crates/snapshot-core/tests/common/mod.rs`
- Modify: `crates/snapshot-core/Cargo.toml` (`cargo add ignore walkdir globset rayon -p snapshot-core`, `cargo add --dev tempfile -p snapshot-core`), `lib.rs` (`pub mod defaults; mod ignore_rules;`)

**Interfaces:**
- Consumes: `Reason`, `Warning` (Task 1).
- Produces:
  ```rust
  // defaults.rs
  pub const DEFAULT_IGNORES: &str; // gitignore syntax, one pattern per line, contents below
  // ignore_rules.rs (crate-private)
  pub(crate) struct IgnoreStack { .. }
  impl IgnoreStack {
      pub fn new(root: &Path, defaults: &str, warnings: &mut Vec<Warning>) -> Self;
      /// Load `.snapshotignore` and `.gitignore` from `dir` (absolute) as level `depth`.
      pub fn push_dir(&mut self, dir: &Path, depth: usize, warnings: &mut Vec<Warning>);
      /// Drop levels for folders at depth >= `depth` (we left them).
      pub fn truncate(&mut self, depth: usize);
      /// `None` = not ignored. Applies the precedence in Global Constraints.
      pub fn check(&self, abs: &Path, is_dir: bool) -> Option<Reason>;
  }
  ```

`DEFAULT_IGNORES` contents (generic entries from v3.2's list; dropped as project-specific: `public`, `migrations`, `data`, `generated`, `components`, `assets`, `README.md`, `.gitignore`, `auto.py`, `auto_v2.py`, `snapshot`):
```
.git/
node_modules/
.next/
.vercel/
__pycache__/
.venv/
venv/
dist/
build/
target/
.cache/
coverage/
.DS_Store
.env
.env.*
!.env.example
*.log
package-lock.json
yarn.lock
pnpm-lock.yaml
next-env.d.ts
favicon.ico
codebase_snapshot.md
codebase_snapshot.txt
```

- [ ] **Step 1: Write the failing tests** (`ignore_rules.rs` `#[cfg(test)]`, using `tempfile` directly). Each builds a tiny tree, calls `new` + `push_dir` for each folder on the path, then `check`:

```rust
#[test] fn nested_gitignore_applies_below_its_folder()   // src/.gitignore "*.tmp": src/a.tmp ignored, a.tmp at root not
#[test] fn deeper_negation_beats_shallower_ignore()        // root "*.log", src/.gitignore "!keep.log": src/keep.log not ignored
#[test] fn snapshotignore_beats_gitignore()                // root .gitignore "!x.txt"... root .snapshotignore "x.txt": ignored, Reason file == ".snapshotignore"
#[test] fn dir_only_and_anchored_patterns()                // "build/" ignores dir build not file build; "/root.txt" ignores root.txt not sub/root.txt
#[test] fn double_star()                                   // "a/**/z.txt" ignores a/b/c/z.txt
#[test] fn defaults_are_lowest_and_env_example_survives()  // .env ignored with DefaultIgnore{".env"}; .env.example None; root .gitignore "!.env" makes .env None
#[test] fn crlf_and_bad_lines()                            // .gitignore b"*.log  \r\n[\r\n" (trailing spaces, invalid glob): x.log ignored, one warning naming .gitignore
#[test] fn truncate_forgets_left_folders()                 // after truncate(1), src/.gitignore no longer applies to b.tmp at root
```
Assert the exact `Reason` in at least `nested_gitignore_applies_below_its_folder`: `Some(Reason::IgnoreFile { file: "src/.gitignore".into(), pattern: "*.tmp".into() })`.

- [ ] **Step 2: Run** `cargo test -p snapshot-core ignore_rules`. Expected: FAIL (not defined).

- [ ] **Step 3: Implement** with `ignore::gitignore::{GitignoreBuilder, Gitignore}`: one `Gitignore` per ignore file, built with `GitignoreBuilder::new(dir)` so patterns are relative to their own folder, `.case_insensitive(cfg!(windows))`. Defaults use the scan root and `add_line(None, line)`. `check`: walk `.snapshotignore` levels deepest→root, then `.gitignore` deepest→root, then defaults; on the first `Match::Ignore(glob)` return the reason (`glob.from()` made relative and `/`-separated for `file`, `glob.original()` for `pattern`); on the first `Match::Whitelist` return `None`. Partial build errors (`GitignoreBuilder::add` returns them) become one `Warning` per file, keeping the good lines. Strip `\r` is handled by the crate; verify with the test, don't pre-process.

- [ ] **Step 4: Run** `cargo test -p snapshot-core`. Expected: all pass.

- [ ] **Step 5: Commit** `feat(core): nested ignore rules with .snapshotignore precedence and defaults`

---

### Task 3: Scan

**Files:**
- Create: `crates/snapshot-core/src/scan.rs`
- Modify: `lib.rs` (`pub mod scan; pub use scan::{scan, Scan, ScanOptions, Entry};`)
- Test: `crates/snapshot-core/tests/scan.rs`

**Interfaces:**
- Consumes: `IgnoreStack`, `is_binary`, `language_for`, `Reason`, `DEFAULT_IGNORES`.
- Produces:
  ```rust
  pub struct ScanOptions { pub use_ignore_files: bool, pub include_hidden: bool, pub default_ignores: String }
  impl Default for ScanOptions // true, true, DEFAULT_IGNORES.to_string()
  #[derive(Debug, Clone)]
  pub struct Entry {
      pub path: String, pub is_dir: bool, pub size: u64, pub binary: bool,
      pub language: Option<&'static str>,
      pub excluded: Option<Reason>, // only DefaultIgnore | IgnoreFile | Hidden | Symlink | Unreadable here
  }
  pub struct Scan { pub root: PathBuf, pub entries: Vec<Entry>, pub warnings: Vec<Warning> }
  pub fn scan(root: &Path, opts: &ScanOptions) -> std::io::Result<Scan>
  ```
  The root itself is not an entry. Excluded folders are entries with no children listed. Not-excluded folders are entries too (the VS Code tree needs them).

- [ ] **Step 1: Write the failing tests** (`tests/scan.rs`, `mod common;`)

```rust
#[test] fn lists_files_sorted_with_relative_slash_paths()  // a/b.rs, a/a.rs, z.rs -> paths ["a", "a/a.rs", "a/b.rs", "z.rs"], "a" has is_dir
#[test] fn ignored_dir_is_pruned_and_explained()           // node_modules/x/y.js -> one entry "node_modules" is_dir, excluded DefaultIgnore{"node_modules/"}; no entry starts with "node_modules/"
#[test] fn dotfiles_included_by_default()                  // .github/workflows/ci.yml and .env.example present and not excluded; .env excluded
#[test] fn no_hidden_excludes_dotfiles()                   // include_hidden=false: ".github" entry excluded Hidden, not descended
#[test] fn use_ignore_files_false_ignores_gitignore()      // .gitignore "*.rs": with false, a.rs not excluded
#[test] fn binary_and_language_filled()                    // logo.png with NUL -> binary; main.rs -> language Some("rust"), size == byte length
#[test] fn root_errors() // scan(missing) is Err; scan(path_to_a_file) is Err
#[cfg(unix)] #[test] fn symlink_not_followed()             // loop -> . ; entry "loop" excluded Symlink; scan returns
#[cfg(unix)] #[test] fn unreadable_dir_becomes_warning()   // chmod 000 secret/; warnings has path "secret"; other files listed (skip if running as root)
#[test] fn deterministic() // two scans of the same fixture give identical (path, excluded) lists
```

- [ ] **Step 2: Run** `cargo test -p snapshot-core --test scan`. Expected: FAIL.

- [ ] **Step 3: Implement `scan`.** Algorithm (sequential walk keeps order and pruning simple; only the sniff is parallel):
  1. `root.metadata()?`; if not a dir, return `io::ErrorKind::NotADirectory`.
  2. `IgnoreStack::new(root, &opts.default_ignores, ..)`; if `use_ignore_files`, `push_dir(root, 0)`.
  3. Iterate `WalkDir::new(root).min_depth(1).sort_by_file_name().follow_links(false)` manually (`while let Some(r) = it.next()`). `Err` → `Warning` with the path and message, continue. For each entry at depth `d`: `stack.truncate(d)`; compute `excluded` in order: symlink → `Symlink`; name starts with `.` and `!include_hidden` → `Hidden`; else `stack.check`. If it's an excluded dir: `it.skip_current_dir()`. If it's an included dir and `use_ignore_files`: `stack.push_dir(abs, d)`.
  4. After the walk, fill `binary` for files with `excluded == None` in parallel (`rayon` `par_iter_mut`): read up to 8000 bytes; read error → `excluded = Some(Unreadable)` and a warning (collect warnings from the parallel pass, then append in path order).
  `size` from walkdir metadata (0 for dirs).

- [ ] **Step 4: Run** `cargo test -p snapshot-core`. Expected: all pass.

- [ ] **Step 5: Commit** `feat(core): scan with pruning, dot-file setting, symlink policy and warnings`

---

### Task 4: Select (filters + overrides) — the v3.2 regression suite

**Files:**
- Create: `crates/snapshot-core/src/select.rs`; Test: `crates/snapshot-core/tests/select.rs`
- Modify: `lib.rs` (`pub mod select; pub use select::{select, explain, Filters, Override, Overrides, Decision};`)

**Interfaces:**
- Consumes: `Scan`, `Entry`, `Reason`.
- Produces:
  ```rust
  #[derive(Debug, Clone)]
  pub struct Filters { pub max_size: Option<u64>, pub disabled_extensions: BTreeSet<String>,
                       pub include_globs: Vec<String>, pub exclude_globs: Vec<String> }
  impl Default for Filters // max_size: Some(200 * 1024), rest empty
  #[derive(Debug, Clone, Copy, PartialEq, Eq)]
  pub enum Override { Include, Exclude }
  pub type Overrides = BTreeMap<String, Override>; // key: relative path, file or folder (no trailing '/')
  #[derive(Debug)]
  pub struct Decision<'a> {
      pub entry: &'a Entry,
      pub included: bool,
      pub rule: Option<Reason>,          // what the rules alone decided; None = rules include it
      pub overridden_by: Option<&'a str>, // the override key that decided `included`, if any
  }
  pub fn select<'a>(scan: &'a Scan, filters: &Filters, overrides: &'a Overrides)
      -> Result<Vec<Decision<'a>>, globset::Error>; // one Decision per entry, same order
  /// Decision for `path`, or for its nearest excluded ancestor folder if `path` is inside a pruned folder.
  pub fn explain<'a, 'b>(decisions: &'b [Decision<'a>], path: &str) -> Option<&'b Decision<'a>>;
  ```

- [ ] **Step 1: Write the failing tests** (`tests/select.rs`; scan a fixture, then select):

```rust
#[test] fn toggle_off_then_on_returns_same_result()  // for each filter (max_size, disabled ext "rs", exclude glob "src/**", include glob "*.md"): default -> changed -> default gives equal (path, included) lists. This is the v3.2 checkbox bug.
#[test] fn size_limit_boundaries()                   // max 10: 10-byte file included, 11-byte excluded TooLarge{11,10}, 0-byte included; max_size None includes all
#[test] fn extension_filter()                        // disabled {"js"}: a.test.js and B.JS excluded Extension{"js"}; Makefile (no ext) included
#[test] fn exclude_beats_include_glob()              // include "src/**", exclude "src/gen/**": src/gen/a.rs ExcludeGlob; README.md NotInIncludeGlobs; src/a.rs included
#[test] fn binary_excluded()                         // NUL file -> rule Some(Binary), included false
#[test] fn override_include_beats_rule()             // a.log ignored by .gitignore; overrides {"a.log": Include} -> included true, rule still Some(IgnoreFile..), overridden_by Some("a.log")
#[test] fn override_exclude_beats_inclusion()        // {"src": Exclude} -> src/a.rs included false, overridden_by Some("src")
#[test] fn nearest_override_wins()                   // {"src": Exclude, "src/keep.rs": Include} -> keep.rs included, other src files not
#[test] fn overrides_survive_rescan()                // same Overrides map applied to a second scan after adding an unrelated file: same decisions for the original paths
#[test] fn explain_inside_pruned_dir()               // explain(&d, "node_modules/x/y.js") returns the "node_modules" decision; explain(&d, "nope") is None
#[test] fn bad_glob_is_error()                       // exclude_globs ["a/[b"] -> Err
```

- [ ] **Step 2: Run** `cargo test -p snapshot-core --test select`. Expected: FAIL.

- [ ] **Step 3: Implement.** Build two `GlobSet`s once per call (`GlobBuilder::new(p).case_insensitive(cfg!(windows)).literal_separator(true)`). Rule order for a file (first hit wins): `entry.excluded` → `Binary` → `TooLarge` (size > limit) → `Extension` (lowercased) → `ExcludeGlob` → `NotInIncludeGlobs` (only if include_globs non-empty). Folders: `rule = entry.excluded.clone()`. Override lookup: the entry path, then each parent prefix up to the root; first key found decides `included`. No state is stored between calls; that is what makes the toggle test pass by construction.

- [ ] **Step 4: Run** `cargo test -p snapshot-core`. Expected: all pass.

- [ ] **Step 5: Commit** `feat(core): selection from rules plus user overrides, explain()`

---

### Task 5: CLI `--list` and `--explain`

**Files:**
- Modify: `crates/snapshot-cli/Cargo.toml` (`cargo add clap -F derive -p snapshot-cli`), `crates/snapshot-cli/src/main.rs`
- Test: `crates/snapshot-cli/tests/cli.rs` (runs `env!("CARGO_BIN_EXE_snapshot")` with `std::process::Command`; fixtures via `tempfile` dev-dependency)

**Interfaces:**
- Consumes: `scan`, `ScanOptions`, `select`, `explain`, `Filters`, `Reason: Display`.
- Produces the command line:
  ```
  snapshot [PATH]            (default ".")
    --list                   print the selection (also the default action in Phase 1)
    --explain <FILE>         print the decision for one path (relative to PATH)
    --max-size-kb <N>        default 200
    --no-size-limit
    --disable-ext <EXT>      repeatable, without the dot
    --include <GLOB>         repeatable
    --exclude <GLOB>         repeatable
    --no-ignore-files        don't read .gitignore / .snapshotignore
    --no-defaults            don't apply the built-in default ignores
    --no-hidden              exclude dot-files and dot-folders
    --version
  ```
  `--list` output, one line per file and per excluded folder (included folders are omitted), in scan order, two-space separated:
  ```
  included  src/main.rs
  excluded  node_modules/  default ignore (`node_modules/`)
  
  2 included, 1 excluded
  ```
  `--explain` output: `<path>: included` or `<path>: excluded: <reason>`; if the decision came from an ancestor folder: `<path>: excluded: inside node_modules/, default ignore (`node_modules/`)`. ASCII only, so the Windows console never garbles it. Warnings go to stderr as `warning: <path>: <message>`. Exit codes: 0 ok, 1 runtime error (bad root, bad glob, `--explain` path not found), 2 usage error (clap).

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn list_shows_included_and_reasons()   // fixture: src/main.rs, node_modules/a.js, a.log + .gitignore "*.log"; stdout contains "included  src/main.rs", "excluded  node_modules/  default ignore (`node_modules/`)", "excluded  a.log  ignored by .gitignore (`*.log`)"; exit 0
#[test] fn explain_file_inside_pruned_dir()     // --explain node_modules/a.js -> stdout starts "node_modules/a.js: excluded: inside node_modules/"
#[test] fn explain_missing_path_exits_1()
#[test] fn bad_root_exits_1()                  // nonexistent dir and a file path: exit 1, stderr starts "error:"
#[test] fn flags_change_selection()            // --disable-ext rs excludes src/main.rs; --no-defaults lists node_modules/a.js as included
#[test] fn version_flag()                      // stdout == "snapshot 0.1.0\n"
```

- [ ] **Step 2: Run** `cargo test -p snapshot-cli`. Expected: FAIL.

- [ ] **Step 3: Implement** `main.rs`: clap derive struct → `ScanOptions` (`default_ignores` = empty string with `--no-defaults`) and `Filters` → `scan` → `select` (empty `Overrides` until `.snapshot.toml` in Phase 3) → print. Errors print `error: <message>` to stderr and `std::process::exit(1)`. No `--json` yet (Phase 3, with the summary type).

- [ ] **Step 4: Run** `cargo test --workspace`. Expected: all pass.

- [ ] **Step 5: Commit** `feat(cli): --list and --explain`

---

### Task 6: Git differential test, performance baseline, docs

**Files:**
- Create: `crates/snapshot-core/tests/git_differential.rs`, `docs/benchmarks.md`
- Modify: `CHANGELOG.md`, `README.md` (usage section with `--list` / `--explain` examples)

**Interfaces:**
- Consumes: `scan`, `ScanOptions`.

- [ ] **Step 1: Write the test** `matches_git_check_ignore`: fixture with root and nested `.gitignore` covering negation (`!keep.log`), dir-only (`build/`), anchored (`/root.txt`), `**` (`a/**/z.txt`), a comment line, an escaped `\#hash.txt`, and files that hit and miss each rule. Run `git init -q` in it. Scan with `ScanOptions { use_ignore_files: true, include_hidden: true, default_ignores: ".git/\n".into() }`. For every entry except `.git`, run `git check-ignore -q --no-index -- <path>` (append `/` for dirs) with env `GIT_CONFIG_GLOBAL=<empty temp file>` and `GIT_CONFIG_NOSYSTEM=1`, and assert `entry.excluded.is_some() == (exit code == 0)`, collecting all mismatches and failing once with the full list. Skip with a printed note if `git --version` fails.

- [ ] **Step 2: Run** `cargo test -p snapshot-core --test git_differential`. Expected: PASS. A mismatch is either our bug (fix in `ignore_rules.rs`) or a known `ignore`-crate difference (document it in `docs/decisions.md` and drop that case from the fixture; per decisions, "matches git on our fixture set").

- [ ] **Step 3: Record the baseline.** `cargo build --release`, then for each target time `target\release\snapshot.exe --list <dir> > $null` with PowerShell `Measure-Command`, three runs, cold and warm: `C:\dev\chubby-cheeks`, `C:\dev\lectern`, `C:\dev\trio-sportsbd`, and `%USERPROFILE%\.rustup` (large, no ignore files). Write `docs/benchmarks.md`: machine, date, entry count, median time. Spec target: 100k-file repo scan under 2 s. If missed, note it; parallelising the walk is a follow-up, not part of this task.

- [ ] **Step 4: Docs.** CHANGELOG `## Unreleased` gets one line per feature (scan, ignore rules, select, CLI). README gets the flag list and two examples.

- [ ] **Step 5: Run** `cargo test --workspace && cargo clippy --workspace -- -D warnings`. Expected: pass, no warnings.

- [ ] **Step 6: Commit** `test: git differential ignore test; docs: Phase 1 baseline`

---

## Deliberately not in Phase 1

| Item | Why not now | When |
|---|---|---|
| Re-including a file inside an ignored folder | Needs on-demand listing of a pruned folder; that's a VS Code tree interaction | Phase 4 (server `list children`) |
| Folder checked/partial/unchecked state | Only a UI needs it; computed from `Decision`s | Phase 4 |
| Parallel directory walk | Sequential walk + parallel sniff may already meet the budget; measure first (Task 6) | Only if the baseline misses 2 s / 100k files |
| `.git/info/exclude`, global git excludes | Rarely matter for snapshots; easy to add as extra levels in `IgnoreStack` | Phase 3 with git integration |
| `--json` output, `.snapshot.toml`, profiles, overrides from a file | Need the config schema | Phase 3 |
| Excluding our own output file | No output file exists yet | Phase 2 |
| Non-UTF-8 file names | Converted lossily (Windows names are always valid; rare on Linux) | Revisit if reported |
