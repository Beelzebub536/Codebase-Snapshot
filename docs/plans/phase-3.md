# Phase 3 Implementation Plan: tokens, git mode, config

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The core is feature-complete for v1. Every snapshot reports its token cost per file and in total for a chosen model, with context-window percentage and the heaviest files. `--changed` / `--staged` / `--untracked` / `--since <ref>` snapshot only what git says changed. Settings come from `.snapshot.toml`, a per-user config and named profiles, with a fixed precedence.

**Architecture:** Three new core modules: **tokens** (model table as embedded TOML data + an exact BPE counter or a labelled estimate), **git** (one `git status` / `git diff` call with argument arrays → a set of changed paths that `select` treats as one more filter), **config** (TOML layers merged in precedence order into the existing `ScanOptions`, `Filters`, `Options` and `Overrides`). `generate` now renders and counts each file in the parallel stage. The CLI turns its flags into one more config layer.

**Tech Stack:** `tiktoken-rs` (offline o200k/cl100k BPE), `toml` + `serde` + `serde_ignored` (unknown-key warnings), `dirs` (per-user config folder), `clap_complete` (shell completions).

**Spec:** [docs/spec.md](../spec.md) sections 4.5, 4.7, 5.1 (tokens, git, config, warnings), 5.2, 9.7; [docs/decisions.md](../decisions.md) overrides.

## Where we are

| Phase | What | Status |
|---|---|---|
| 1 | Scan, ignore rules, select, `--list` / `--explain` | done |
| 2 | Decode, strip comments, transform, 4 formats, writer | done ([phase-2.md](phase-2.md)) |
| **3** | **Tokens, git mode, config + profiles** | **this plan** |
| 4 | `snapshot-server` (JSON-RPC) + VS Code extension | next |

Why now: the VS Code extension (Phase 4) shows a live token bar, a "changed files only" mode and reads `.snapshot.toml`; all three must exist in the core first so the extension stays a thin UI.

## Global Constraints

- Token counts say whether they are exact: `exact: true` only for models whose BPE ships offline (OpenAI family via tiktoken). All others are labelled estimates: `ceil(chars / chars_per_token)` with the ratio from the model table.
- The model table is data: `crates/snapshot-core/src/models.toml`, embedded with `include_str!`; `.snapshot.toml` / user config can add or override models under `[models.<name>]`. Unknown model name → error listing the known names.
- Context percentage = `tokens * 100 / context_window`, may exceed 100, printed with one decimal.
- Git runs as `Command::new("git")` with an argument array and `current_dir(root)`; refs are passed after validation (must not start with `-`) and paths after `--`. Never a shell string.
- Git mode is a selection filter: a file not in the changed set gets `Reason::NotChanged`. Deleted files are not listed (they have no content). Paths from git are converted from repo-relative to scan-root-relative (the repo root may be above the scan root; files outside the scan root are dropped).
- Git errors are clear messages: git not installed → `git is not installed or not on PATH`; not a repo → `<path> is not inside a git repository`; bad ref → git's own stderr, first line.
- Config schema `version = 1`. Unknown keys → one warning each, naming the key path (e.g. `output.formatt`). Wrong types → error naming the file, key and line (the `toml` crate's message includes line and column). A future version (`version = 2`) → error `unsupported config version 2 (this snapshot supports 1)`.
- Precedence, lowest first: built-in defaults < user config (`<config dir>/snapshot/config.toml`) < project `.snapshot.toml` (scan root) < selected profile (`[profiles.<name>]` from either file, project wins) < CLI flags < `[overrides]` (user include/exclude per path, already highest by design of `select`).
- Every config field is optional so layers merge field by field.
- Phase 1 deferred minor fixed here: error messages print the path once (`error: <message>`), and ignore-file warnings use the relative path only.
- Code style: [CLAUDE.md](../../CLAUDE.md).

## Review Focus

1. **A path or ref containing `;`, `&`, `$()`, quotes, or starting with `-`**: expect no command injection and no option injection; a `-`-leading ref is rejected with a clear error. Test in Task 3 (`ref_cannot_inject_options`, `paths_with_shell_characters`).
2. **Repo with no commits / not a repo / scan root below the repo root**: `--changed` works, a clear error, and paths map correctly. Tests in Task 3.
3. **Config typo** (`formatt = "xml"`) and **wrong type** (`max_size_kb = "big"`): warning naming `output.formatt`; error naming the key and line. Tests in Task 4.
4. **Huge output vs small context**: percentage over 100 printed honestly (e.g. `412.3%`). Test in Task 1 (`context_percentage_over_100`).
5. **Emoji / CJK / minified code token counts**: exact counter returns tiktoken's numbers; estimate counts chars, not bytes. Test in Task 1 (`unicode_counts_chars_not_bytes`).

---

## File structure

```
crates/snapshot-core/src/
  models.toml   default model table (data)
  tokens.rs     Model, ModelTable, count()
  git.rs        GitMode, changed_files()
  config.rs     Config layers, load_layers(), resolve()
  select.rs     Filters gains `only: Option<BTreeSet<String>>`
  reason.rs     Reason::NotChanged
  render.rs     write_file loses `first`; separator(); what-changed placeholder
  generate.rs   parallel render + count; Summary gains tokens/per-file counts
crates/snapshot-cli/src/main.rs   flags -> config layer; --model --json --changed --staged --untracked --since --profile --what-changed --completions
docs/config.md                    every config key, documented
```

---

### Task 1: Tokens

**Files:** Create `src/models.toml`, `src/tokens.rs`; modify `Cargo.toml` (`cargo add tiktoken-rs serde -F serde/derive toml -p snapshot-core`), `lib.rs` (`pub mod tokens;`).

**Interfaces:**
- Produces:
  ```rust
  #[derive(Debug, Clone, PartialEq, serde::Deserialize)]
  pub struct ModelSpec { pub context_window: u64, pub tokenizer: String } // "o200k_base" | "cl100k_base" | "estimate"
      // + `#[serde(default)] pub chars_per_token: Option<f64>` required when tokenizer == "estimate"
  pub struct Model { pub name: String, pub context_window: u64, pub exact: bool, /* private counter */ }
  impl Model {
      pub fn count(&self, text: &str) -> usize;
      pub fn percent(&self, tokens: usize) -> f64;
  }
  /// Built-in table plus `extra` (from config), extra wins on name clash.
  pub fn model(name: &str, extra: &BTreeMap<String, ModelSpec>) -> Result<Model, String>;
  pub fn model_names(extra: &BTreeMap<String, ModelSpec>) -> Vec<String>;
  pub const DEFAULT_MODEL: &str = "gpt-4o";
  ```
  `Model` is `Send + Sync` (the BPE is shared across rayon threads; build it once per `model()` call).
  `models.toml` contents (comment at top: values are editable defaults, verify against vendor docs):
  ```toml
  [gpt-4o]        context_window = 128000   tokenizer = "o200k_base"
  [gpt-4.1]       context_window = 1047576  tokenizer = "o200k_base"
  [gpt-4]         context_window = 8192     tokenizer = "cl100k_base"
  [claude]        context_window = 200000   tokenizer = "estimate"  chars_per_token = 3.5
  [gemini]        context_window = 1048576  tokenizer = "estimate"  chars_per_token = 4.0
  [deepseek]      context_window = 128000   tokenizer = "estimate"  chars_per_token = 3.8
  [llama]         context_window = 128000   tokenizer = "estimate"  chars_per_token = 3.8
  ```
  (one key per line in the real file; the table form above is shorthand)

- [ ] **Step 1: Failing unit tests**
  ```rust
  #[test] fn exact_counts_match_tiktoken()   // model("gpt-4o").count("hello world") == 2; exact == true
  #[test] fn estimate_is_labelled()           // model("claude").exact == false; count of 35 ASCII chars == 10
  #[test] fn unicode_counts_chars_not_bytes() // claude: count("😀😀😀😀😀😀😀") == 2 (7 chars / 3.5)
  #[test] fn context_percentage_over_100()    // gpt-4 (8192): percent(33_776) is ~412.3
  #[test] fn unknown_model_lists_names()      // model("gtp-4o") is Err containing "gpt-4o" and "claude"
  #[test] fn extra_models_override()          // extra {"claude": {context_window: 1_000_000, tokenizer:"estimate", chars_per_token: Some(3.5)}} -> context 1_000_000
  ```
- [ ] **Step 2: Run** `cargo test -p snapshot-core tokens`. Expected: FAIL.
- [ ] **Step 3: Implement.** Parse the embedded table with `toml::from_str::<BTreeMap<String, ModelSpec>>`; tiktoken via `tiktoken_rs::o200k_base()` / `cl100k_base()`, counting with `encode_ordinary(text).len()`; estimate = `(text.chars().count() as f64 / ratio).ceil()`.
- [ ] **Step 4: Run** `cargo test -p snapshot-core`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(core): token counting with exact BPE or labelled estimates`

---

### Task 2: Count while generating; heaviest files

**Files:** Modify `src/render.rs`, `src/generate.rs`, `tests/generate.rs`, render unit tests.

**Interfaces:**
- Consumes: `Model`.
- Changes:
  ```rust
  // render.rs: write_file loses its `first` parameter; JSON blocks have no leading comma.
  pub fn write_file(out: &mut dyn Write, format: Format, path: &str, language: Option<&str>, content: &str) -> io::Result<()>
  /// Bytes between two file blocks: b"," for JSON, b"" otherwise.
  pub fn separator(format: Format) -> &'static [u8]
  // generate.rs
  pub struct Options { pub transform: TransformOptions, pub format: Format, pub tree: bool, pub what_changed: bool }
  pub struct Summary { pub files: usize, pub lines: usize, pub bytes: u64, pub tokens: usize,
                       pub file_tokens: Vec<(String, usize)>, pub warnings: Vec<Warning> }
  pub fn generate(scan: &Scan, decisions: &[Decision], opts: &Options, model: &Model, out: &mut dyn Write) -> io::Result<Summary>
  ```
  `what_changed` (Markdown only): after each file block, `> **What changed:** <!-- describe the change -->\n\n` (v3.2 parity).
  Each file block is rendered **and counted** in the parallel stage. `tokens` = header + all blocks + separators + footer, each counted separately and summed (stated in docs as "per block, exact for exact models"). `file_tokens` = (path, tokens of that file's block), in output order.

- [ ] **Step 1: Failing tests** — update existing generate tests to pass `&model("gpt-4o", &BTreeMap::new()).unwrap()`, plus:
  ```rust
  #[test] fn tokens_sum_and_per_file()    // testdata/project: file_tokens.len() == 5; sum(file_tokens) < tokens; tokens > 0
  #[test] fn what_changed_placeholder()   // Options{what_changed: true}: output contains "> **What changed:**" 5 times
  ```
  Goldens must not change (render output is identical); re-run `golden_every_format` unchanged.
- [ ] **Step 2: Run** `cargo test -p snapshot-core`. Expected: FAIL (signature).
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p snapshot-core`. Expected: PASS, goldens untouched (`git status testdata` clean).
- [ ] **Step 5: Commit** `feat(core): per-file and total token counts while generating`

---

### Task 3: Git changed-files mode

**Files:** Create `src/git.rs`; modify `src/select.rs` (`Filters.only`), `src/reason.rs` (`NotChanged` → display `not changed in git`), `lib.rs`; test `tests/git.rs`.

**Interfaces:**
- Produces:
  ```rust
  #[derive(Debug, Clone, PartialEq, Eq)]
  pub enum GitMode { Changed, Staged, Untracked, Since(String) }
  /// Scan-root-relative '/' paths of files git reports for `mode`, deleted files excluded.
  pub fn changed_files(root: &Path, mode: &GitMode) -> Result<BTreeSet<String>, String>
  // select.rs: Filters { .., pub only: Option<BTreeSet<String>> }  (None = no git filter); checked last in the file rule order
  ```
  Commands: repo top: `git rev-parse --show-toplevel`. Changed/Staged/Untracked: `git status --porcelain=v1 -z --untracked-files=all` (Changed = every entry except `D` in both columns; Staged = X not in `' '`,`'?'`,`'D'`; Untracked = `??`; renames `R` give the new path). Since(ref): `git diff --name-only -z --diff-filter=d <ref> --` plus untracked from status.

- [ ] **Step 1: Failing tests** (`tests/git.rs`, skip with a note if git is missing; every git call in tests uses env `GIT_CONFIG_GLOBAL=<empty file>`, `GIT_CONFIG_NOSYSTEM=1` and sets `user.name`/`user.email` via `-c`):
  ```rust
  #[test] fn changed_staged_untracked()     // commit a.rs,b.rs; modify a.rs; stage new c.rs; create d.rs untracked; delete b.rs
                                            // Changed == {a.rs, c.rs, d.rs}; Staged == {c.rs}; Untracked == {d.rs}
  #[test] fn since_ref()                    // commit a.rs (c1); commit b.rs (c2); Since("HEAD~1") == {b.rs}
  #[test] fn repo_without_commits()         // git init; create a.rs; Changed == {a.rs}
  #[test] fn not_a_repo_is_clear_error()    // Err contains "is not inside a git repository"
  #[test] fn scan_root_below_repo_root()    // repo with sub/x.rs and y.rs changed; changed_files(repo/sub) == {x.rs}
  #[test] fn ref_cannot_inject_options()    // Since("--output=pwned") is Err mentioning the ref; no file "pwned" created
  #[test] fn paths_with_shell_characters()  // untracked file named "a;b&$(x)'q.rs" -> returned verbatim
  #[test] fn only_filter_in_select()        // Filters{only: Some({"a.rs"})}: b.rs rule == Some(NotChanged)
  ```
- [ ] **Step 2: Run** `cargo test -p snapshot-core --test git`. Expected: FAIL.
- [ ] **Step 3: Implement.** A private `fn git(root: &Path, args: &[&str]) -> Result<Vec<u8>, String>` maps spawn `NotFound` to the not-installed message and non-zero exit to the first stderr line (with "not a git repository" mapped to the clear message). Split `-z` output on NUL; status entries for renames consume the following NUL field (old path).
- [ ] **Step 4: Run** `cargo test -p snapshot-core`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(core): git changed / staged / untracked / since-ref selection`

---

### Task 4: Config files and profiles

**Files:** Create `src/config.rs`, `docs/config.md`; modify `Cargo.toml` (`cargo add serde_ignored dirs -p snapshot-core`), `lib.rs`; test `tests/config.rs`.

**Interfaces:**
- Produces:
  ```rust
  #[derive(Debug, Clone, Default, serde::Deserialize)]
  pub struct Layer {                      // every field optional
      pub version: Option<u32>,
      pub scan: ScanLayer,                // use_ignore_files, include_hidden, default_ignores: Option<Vec<String>>
      pub filters: FilterLayer,           // max_size_kb (0 = no limit), disabled_extensions, include, exclude
      pub output: OutputLayer,            // format ("md"|"xml"|"txt"|"json"), keep_comments, strip_docstrings,
                                          // blank_lines ("keep"|"collapse"|"remove"), keep_trailing_whitespace,
                                          // line_numbers, tree, what_changed, model
      pub overrides: OverrideLayer,       // include: Vec<String>, exclude: Vec<String>  (paths)
      pub models: BTreeMap<String, ModelSpec>,
      pub profiles: BTreeMap<String, Layer>,
  }
  impl Layer { pub fn merge(self, higher: Layer) -> Layer } // field by field, `higher` wins; lists replace, maps merge
  /// Parse one file. Unknown keys -> warnings; bad types / version -> Err naming file, key and line.
  pub fn parse(text: &str, file: &str) -> Result<(Layer, Vec<Warning>), String>
  /// user config + project `.snapshot.toml` (each optional) merged, then profile applied.
  pub fn load(root: &Path, profile: Option<&str>) -> Result<(Layer, Vec<Warning>), String>
  pub struct Resolved { pub scan: ScanOptions, pub filters: Filters, pub options: Options, pub overrides: Overrides,
                        pub model: Model }
  pub fn resolve(layer: Layer) -> Result<Resolved, String>
  ```
  `load` reads the user config from `dirs::config_dir()/snapshot/config.toml`; the env var `SNAPSHOT_CONFIG_DIR` replaces that folder (tests use it; documented). Unknown profile name → error listing available profiles.

- [ ] **Step 1: Failing tests** (`tests/config.rs`)
  ```rust
  #[test] fn defaults_when_no_files()        // resolve(Layer::default()) == built-in ScanOptions/Filters/Options, model gpt-4o
  #[test] fn precedence()                    // user: format="xml", max_size_kb=10; project: format="json"; profile p: line_numbers=true; CLI layer: format="txt"
                                             //   -> format Text, max_size 10 KB, line_numbers true
  #[test] fn project_profile_wins_over_user_profile()
  #[test] fn unknown_key_warns()             // "[output]\nformatt = \"xml\"" -> warning mentioning "output.formatt"
  #[test] fn wrong_type_errors_with_line()   // "[filters]\nmax_size_kb = \"big\"" -> Err containing ".snapshot.toml", "max_size_kb" and "line 2"
  #[test] fn future_version_errors()         // "version = 2" -> Err "unsupported config version 2"
  #[test] fn unknown_profile_lists_names()
  #[test] fn overrides_become_select_overrides() // [overrides] include=["a.log"] exclude=["src"] -> Overrides map
  ```
- [ ] **Step 2: Run** `cargo test -p snapshot-core --test config`. Expected: FAIL.
- [ ] **Step 3: Implement** with `serde_ignored::deserialize(toml::Deserializer::new(text), |path| warn)`. `resolve` maps strings to enums with clear errors (`output.format: expected md, xml, txt or json`).
- [ ] **Step 4: Write `docs/config.md`**: every key, type, default, and a full example file.
- [ ] **Step 5: Run** `cargo test -p snapshot-core`. Expected: PASS.
- [ ] **Step 6: Commit** `feat(core): .snapshot.toml, user config and profiles with precedence`

---

### Task 5: CLI

**Files:** Modify `crates/snapshot-cli/src/main.rs`, `Cargo.toml` (`cargo add clap_complete -p snapshot-cli`), `tests/cli.rs`.

**Interfaces:**
- Consumes: `config::{load, resolve, Layer}`, `git::{changed_files, GitMode}`, `generate`, `Summary`.
- Flags become a `Layer` (a flag that is absent leaves the field `None`). New flags:
  ```
  -m, --model <NAME>      token model (default gpt-4o)
      --profile <NAME>
      --changed | --staged | --untracked | --since <REF>   (mutually exclusive)
      --what-changed      add "What changed" placeholders (Markdown)
      --json              print the run summary as JSON to stdout (with --output; implies not --stdout)
      --completions <SHELL>  print a completion script (bash, zsh, fish, powershell, elvish) and exit
  ```
  Human summary on stderr after `wrote …`: `tokens: 12,345 (gpt-4o, exact) = 9.6% of 128,000` (or `~12,345 (claude, estimate)`), then `heaviest:` and the top 5 files with tokens. `--json` summary: `{"output": path, "files", "lines", "bytes", "tokens", "exact", "model", "context_window", "percent", "heaviest": [{"path","tokens"}], "warnings": [{"path","message"}]}`.
  Exit codes: 0 ok, 1 error, 2 usage. Phase 1 minor: print core errors once (`error: <message>`); scan warnings show the relative path only.

- [ ] **Step 1: Failing tests**
  ```rust
  #[test] fn token_summary_on_stderr()      // stderr contains "tokens: " and "% of 128,000" and "heaviest:"
  #[test] fn json_summary()                  // --json: stdout parses; files == 2; model == "gpt-4o"; exact == true
  #[test] fn project_config_is_used()        // .snapshot.toml [output] format="txt" -> codebase_snapshot.txt written
  #[test] fn flag_beats_config()             // config format txt + `-f md` -> .md written
  #[test] fn changed_mode()                  // git repo, commit a.rs, add untracked b.rs: --changed --stdout contains b.rs only
  #[test] fn completions()                   // --completions bash: exit 0, stdout contains "snapshot"
  #[test] fn error_path_printed_once()       // root is a file: stderr has the path exactly once
  ```
- [ ] **Step 2: Run** `cargo test -p snapshot-cli`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test --workspace`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(cli): tokens, git mode, config, profiles, json summary, completions`

---

### Task 6: Docs and parity check

- [ ] **Step 1:** README: token/git/config usage; link `docs/config.md`. CHANGELOG lines.
- [ ] **Step 2:** `docs/decisions.md`: record macOS case-sensitivity difference (Phase 1 minor) and the token "per block" counting rule.
- [ ] **Step 3:** v3.2 parity checklist (spec 9.9) as a table in `docs/parity.md`: each item → done / replaced / deferred, with where. Tree UI items point to Phase 4.
- [ ] **Step 4: Run** `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings`. Expected: pass.
- [ ] **Step 5: Commit** `docs: Phase 3 usage, config reference, parity checklist`

---

## Deliberately not in Phase 3

| Item | Why not now | When |
|---|---|---|
| Saving profiles | Only a UI saves them | Phase 4 (server `save profile`) |
| Diff hunks in git mode | Spec v2 | v2 |
| Fit-to-budget / chunked output | Spec v2 | v2 |
| Exact Claude/Gemini tokenizers | No offline tokenizer available | when one exists |
| Incremental re-parse speed-up | Perf follow-up from Phase 2 | after Phase 4 |
