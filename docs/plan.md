# Project Plan: Codebase Snapshot v4 (working title: "Snapshot")

> Status: DRAFT v1 for review. Nothing here is code yet. This file is the contract we build against.
> Owner: you (decisions). Author of code: Claude. Last updated: 2026-10-12.

---

## 1. Purpose and goals

### 1.1 What this project is
A tool that packs a codebase into a single clean text file that can be pasted into an AI assistant. It strips what the AI does not need (comments, blank lines, junk files), keeps what it does need (structure, code), and tells you how many tokens the result costs.

This is a ground-up rewrite of the existing C++/ImGui tool (v3.2). The old tool worked for basic use but had design problems (see 1.3), so we are rebuilding it with a proper architecture instead of patching it.

### 1.2 Goals (what "success" means)
1. **One engine, three products.** A Rust core does all the real work. A desktop app, a Python library and a VS Code extension are thin layers on top of it. Same input gives the same output everywhere.
2. **Fast.** Scanning and processing large repositories (100k+ files) should feel instant compared to the old tool. Uses all CPU cores.
3. **Light on memory.** Output is streamed to disk. We never hold the whole project in memory.
4. **Correct.** Comment removal uses real parsers (tree-sitter), not regex. Ignore rules behave exactly like git's. Token counts are honest about being exact or estimated.
5. **Predictable UI.** What you see checked in the tree is exactly what ends up in the output. The "checkbox does nothing" class of bug must be impossible by design.
6. **Easy to install.** `pip install`, one VS Code Marketplace click, one installer. No compiler or extra tools needed by the end user.
7. **Open source and maintainable.** Clear docs, tests, CI, contribution guide, permissive license.

### 1.3 Problems in v3.2 that we are fixing by design
| Problem in old tool | Root cause | Fix in v4 |
|---|---|---|
| Toggling filters appeared to do nothing | Computed state was stored in the `checked` flag and only ever set to false | Selection = automatic rules + separate user overrides, computed on demand |
| `*.log`, `.env*` in config did nothing | Exact string match only | Real glob engine |
| `.github/`, `.env.example` never appeared | Dot-files hidden in scanner | Dot-files are a normal setting, not hardcoded |
| Possible crash/garbage in UI during git refresh | Detached thread mutated the tree while UI drew it | Core is immutable-snapshot based; UI receives events, never shares mutable state |
| UI lag on big projects | Whole-tree recursion every frame, string allocations per node | Flat arena tree, lazy children, virtualized list |
| Slow generation | Parser and query rebuilt per file, full file read into memory | Cached parsers per thread, streaming, parallel workers |
| `.gitignore` only worked at root | Hand-written matcher, single file | Nested ignore files, git-compatible semantics |
| Output broke when a file contained triple backticks | Fixed-length fence | Dynamic fence length |
| Unsafe PDF export via `system()` | String-built shell command | PDF is a later feature, done through safe argument arrays or a library |
| Binary detection by extension only | Static list | Content sniffing plus extension hint |
| README did not describe real features | Docs drifted | Docs are a release-gate item |

### 1.4 Non-goals (v1)
- Not a code search engine, not an AI client, not a code editor.
- Does not call any AI service.
- Does not upload anything anywhere. Everything runs locally.
- Does not try to understand code semantics beyond what tree-sitter gives us.
- No cloud sync of profiles.
- Mobile and web versions.

---

## 2. Deliverables

| # | Deliverable | Form | Audience |
|---|---|---|---|
| A | **Core engine** | Rust library crate | Internal base for everything |
| B | **CLI** | Single executable (`snapshot`) | Power users, CI, our own testing |
| C | **Python library** | PyPI package `snapshot-*` (name TBD) | Developers, data/AI scripters |
| D | **VS Code extension** | VSIX on Marketplace and Open VSX | VS Code, Cursor, VSCodium users |
| E | **Desktop app** | Installer for Windows, macOS, Linux | Non-terminal users |

Order of delivery: A+B first, then C, then D and E (they can share UI code).

---

## 3. Design principles
1. **Core owns the logic, front-ends own presentation.** If a rule can be expressed without a screen, it lives in the core.
2. **Deterministic output.** Same files + same settings = byte-identical output (stable ordering, no timestamps unless requested).
3. **Never crash on user data.** Bad encoding, unreadable file, huge file, symlink loop, permission error: skip with a recorded reason and continue.
4. **Explain every exclusion.** Each excluded file carries a machine-readable reason (binary, too large, ignored by rule X, extension off, user unchecked).
5. **Stream, do not accumulate.** Work is pipelined: discover, process in parallel, write in order.
6. **Cancellable and observable.** Every long job reports progress and can be stopped.
7. **Honest numbers.** Token counts say whether they are exact or estimated.
8. **Small, boring dependencies.** Prefer well-known maintained crates. Pin versions. Track licenses.
9. **Secure by default.** No shell string building, no network, no execution of project code.

---

## 4. Architecture

### 4.1 System diagram
```
                +--------------------------------------------+
                |                CORE (Rust)                 |
                |  discover -> classify -> select ->         |
                |  transform -> render -> count -> write     |
                +---+---------------+------------------+-----+
                    |               |                  |
             PyO3 bindings     CLI binary       JSON-RPC over stdio
                    |               |                  |
             Python library        (tests,        +-----+-------------------+
                                    CI use)       |                         |
                                          VS Code extension (TS)    Desktop app (Tauri)
                                                  \_______ shared UI code _____/
```

### 4.2 Repository layout (monorepo)
```
snapshot/
  Cargo.toml                workspace
  crates/
    snapshot-core/          the engine (pure Rust, no UI, no Python)
    snapshot-cli/           command-line front end
    snapshot-server/        JSON-RPC server over stdio (used by VS Code and desktop)
    snapshot-py/            PyO3 bindings -> Python wheel
  python/                   Python package source, type stubs, tests, docs
  extensions/vscode/        TypeScript extension
  apps/desktop/             Tauri app
  ui/                       shared web UI components (used by extension webview and desktop)
  testdata/                 fixture projects and golden outputs
  docs/                     user and contributor docs
  .github/workflows/        CI, release pipelines
  plan.md  LICENSE  README.md  CONTRIBUTING.md  CHANGELOG.md
```

### 4.3 Core pipeline stages
1. **Discover**: parallel directory walk honoring ignore rules, symlink policy, depth and size limits. Produces a flat list of entries.
2. **Classify**: for each file, determine language, text vs binary (sniff first bytes), size, and automatic exclusion reasons.
3. **Select**: combine automatic rules with user overrides into the final ordered file list.
4. **Transform** (parallel): read file, decode, run enabled transforms: strip comments, strip docstrings, strip trailing whitespace, handle blank lines, add line numbers (using original line numbers), later: skeleton, redact secrets, truncate.
5. **Render**: format each file block in the chosen format (Markdown, XML, text, JSON), with safe fencing.
6. **Count**: tokens per file and total, per chosen model.
7. **Write**: ordered streaming writer to file, stdout, or memory buffer.

### 4.4 Key data model (concepts, not final code)
- **ProjectTree**: flat arena of nodes addressed by integer id. Node = name, parent id, kind (file or dir), size, language, and auto-exclusion reasons. Children loaded lazily by UIs.
- **Selection**: `{ rules_version, overrides: { path -> include | exclude } }`. Effective inclusion is always computed from rules + overrides. Overrides survive rescans and profile reloads.
- **Options**: all transform and output settings. Serializable. Versioned.
- **Profile**: a named Options + filters + overrides bundle.
- **Job**: a running or finished snapshot with progress events, cancel handle and result summary.
- **Result summary**: file count, line count, per-file tokens, total tokens, skipped files with reasons, warnings, duration.

### 4.5 Configuration
- Per-project file: `.snapshot.toml` (checked into git, shared with team).
- Per-user file: platform config dir (global defaults, recent projects).
- Ignore files: `.snapshotignore` (wins), `.gitignore` (nested, git semantics), optional global git ignore.
- Precedence, lowest to highest: built-in defaults, user config, project config, profile, command-line/API arguments, user overrides.
- Schema is versioned (`version = 1`). Unknown keys produce warnings, not crashes.

### 4.6 Output formats
- **Markdown** (default, similar to v3.2): tree block, then each file as heading + fenced block with language tag. Fence length adapts to content.
- **XML**: files in tags (works well with LLMs).
- **Plain text**: simple separators.
- **JSON**: structured, for programs.
- Optional header with settings summary and optional "What changed" placeholders in git mode.

### 4.7 Token counting
- Pluggable counter trait.
- Exact BPE counting where a tokenizer is available offline (OpenAI-family style).
- Clearly labelled estimates for other families (Claude, Gemini, DeepSeek, Llama) unless an exact offline tokenizer is available.
- Model table (name, context window, counter) is data, not code, so it can be updated without a release.

### 4.8 Front-end protocol (desktop and VS Code)
- Core runs as a child process (`snapshot-server`) speaking JSON-RPC over stdio.
- Requests: open project, list children, set rules, set override, get effective selection, start job, cancel job, get preview, count tokens, list/save profiles.
- Notifications: progress, file processed, warning, job finished.
- Protocol is versioned and documented. This is also what keeps the two UIs identical.

### 4.9 Language support (tree-sitter)
- v1 languages: Python, JavaScript, TypeScript, TSX, C, C++, Go, Rust, Java, C#, CSS, HTML, Bash, Ruby, PHP.
- Add real grammars for Kotlin and Swift (v3.2 faked them with other grammars).
- Unknown languages: pass through unchanged (never corrupt).
- Each language has a comment query, a docstring query where applicable, and a skeleton query (v2).
- Safety rule: if parsing fails or the tree has errors beyond a threshold, fall back to leaving the file unchanged and record a warning.

---

## 5. Feature specification per project

Legend: **[v1]** must ship in first release, **[v2]** planned after.

### 5.1 Core engine
- [v1] Parallel scan using all cores, never entering heavy ignored dirs.
- [v1] Git-compatible `.gitignore` (nested), `.snapshotignore`, editable default ignore list with wildcards.
- [v1] Dot-file handling as a setting.
- [v1] Filters: extension, size, include/exclude path globs.
- [v1] Content-based binary detection.
- [v1] Rules and user overrides kept separate.
- [v1] Comment and docstring removal via tree-sitter.
- [v1] Trailing whitespace, blank-line modes, line numbers matching original lines.
- [v1] Tree header, four output formats, safe fencing.
- [v1] Token counts per file and total, per model, with context-window percentage.
- [v1] Top-N heaviest files report.
- [v1] Git: changed vs HEAD, staged, untracked, diff against a given branch or commit. Argument-array process calls only.
- [v1] Config file, profiles, precedence rules.
- [v1] Streaming writer, bounded memory.
- [v1] Cancel, progress, structured warnings.
- [v1] Encoding handling (UTF-8, UTF-8 BOM, UTF-16, fallback lossy), CRLF/LF normalization option.
- [v1] Deterministic output.
- [v2] Skeleton mode (signatures only).
- [v2] Fit-to-token-budget (automatic trimming strategy).
- [v2] Secret redaction.
- [v2] Head/tail truncation of huge files.
- [v2] Chunked output by token budget.
- [v2] Content-hash cache for instant re-runs.
- [v2] Include diff hunks in git mode.

### 5.2 CLI (`snapshot`)
- [v1] `snapshot [path]` with all options as flags.
- [v1] `--list` to dry-run and show what would be included and why files are excluded.
- [v1] `--explain <file>` to show exactly why a file is in or out.
- [v1] `--stdout`, `--output`, `--format`, `--model`, `--profile`, `--changed`, `--since <ref>`.
- [v1] Exit codes that are meaningful for CI. Machine-readable `--json` summary.
- [v1] Shell completions.

### 5.3 Python library
- [v1] `pip install` with prebuilt wheels (Windows, macOS, Linux; x86-64 and ARM where practical). No compiler needed.
- [v1] High-level: `build(path, **options)` returns a result object with `.text`, `.tokens`, `.files`, `.skipped`, `.write(path)`.
- [v1] Low-level: scan, select, override, build, as separate steps.
- [v1] Load `.snapshot.toml` and profiles.
- [v1] Standalone helpers: `count_tokens(text, model)`, `strip_comments(code, language)`.
- [v1] Progress callback, cancellation, release of the GIL during work.
- [v1] Typed API (type stubs, `py.typed`), clear exceptions.
- [v1] Console command `snapshot` installed with the package.
- [v1] Docs with copy-paste examples.
- [v2] Async API, Jupyter display, loaders for popular LLM frameworks.

### 5.4 VS Code extension
- [v1] Sidebar tree view with checkboxes and partial states.
- [v1] Explorer right-click: add/remove from snapshot.
- [v1] Options view (comments, blank lines, format, model, filters).
- [v1] Live token counter and budget bar in status bar.
- [v1] Generate, copy, save, open in editor tab.
- [v1] "Changed files only" (git) and "Snapshot open tabs".
- [v1] Reads `.gitignore`/`.snapshotignore`, reads and writes `.snapshot.toml`.
- [v1] Multi-root workspace support.
- [v1] Progress notification with cancel.
- [v1] Command Palette commands for everything.
- [v1] Bundles the correct native binary per platform.
- [v1] Works in Remote/WSL/SSH where practical (core runs where the files are).
- [v1] Publish to VS Code Marketplace and Open VSX.
- [v2] Auto refresh on file changes, preview panel.

### 5.5 Desktop app
- [v1] Open folder by dialog, drag and drop, recent projects.
- [v1] Virtualized tree with checkboxes, partial states, search, and per-file exclusion badges with reasons.
- [v1] Options, filters, profiles panels. In-app editor for default ignore lists.
- [v1] Preview pane with per-file token counts and heavy-file highlighting.
- [v1] Background generation with progress and cancel.
- [v1] Copy to clipboard, save to file.
- [v1] Git changed-files mode.
- [v1] Dark/light theme, high-DPI, keyboard shortcuts, accessible controls.
- [v1] Installers for Windows, macOS, Linux.
- [v2] PDF export, auto-update, skeleton and budget-fit UI.

---

## 6. Technology choices

| Area | Choice | Why |
|---|---|---|
| Core language | Rust | Memory safety, speed, first-class tree-sitter and ripgrep-style ignore handling, easy parallelism |
| Parsing | tree-sitter (+ per-language grammars) | Accurate comment/structure detection |
| Ignore engine | `ignore` crate family (ripgrep's engine) | Git-compatible, nested, parallel |
| Parallelism | `rayon` or `crossbeam` worker pool | Simple, safe |
| Python bindings | PyO3 + maturin | Standard for Rust wheels |
| Python wheel builds | cibuildwheel / maturin in CI | Reproducible multi-platform wheels |
| Desktop | Tauri (Rust backend, web UI) | Small installers, shares UI code with VS Code extension |
| VS Code extension | TypeScript, VS Code API, webview for rich panels | Required by VS Code |
| Shared UI | A small web UI framework (decision in Phase 0; candidates: Svelte, React) | One UI codebase for two products |
| Config | TOML | Human-friendly, comments allowed |
| CI | GitHub Actions | Free for open source, matrix builds |
| License | MIT or Apache-2.0 (decision in Phase 0) | Permissive, contributor-friendly |

### 6.1 Windows setup note (important for you)
- Your gcc/g++ in MSYS2 will **not** be used for the Rust build.
- Tauri and official Python wheels on Windows expect the **MSVC** Rust toolchain, which needs **Visual Studio Build Tools** (the "Desktop development with C++" workload). Installing this is Phase 0 work and I will guide you click by click.
- You will also need: Rust via `rustup`, Git, Node.js (for the extension and UI), Python.
- MSYS2 stays installed and harmless; we just will not use it for this project.

---

## 7. Roadmap: steps we will take

Each phase has a goal, tasks, deliverables and an **exit gate**. We do not start the next phase until the gate passes.

### Phase 0: Setup and decisions
**Goal:** a working toolchain and a locked spec.
Tasks:
1. Install and verify: Visual Studio Build Tools, Rust (MSVC toolchain), Git, Node.js, Python. You run commands, paste output, I interpret.
2. Create the GitHub repository (or local repo first), license, README skeleton, CONTRIBUTING, code of conduct.
3. Final decisions: project name, license, shared UI framework, minimum supported OS versions and Python versions.
4. Create workspace skeleton and a "hello world" Rust crate, built and run on your machine.
5. Set up CI that builds and runs tests on Windows, macOS, Linux.
Exit gate: `cargo build` and `cargo test` pass locally and in CI. This plan is approved.

### Phase 1: Core engine, part 1 (scan and select)
**Goal:** correct, fast discovery and selection, no transforms yet.
Tasks: project walker, ignore handling, default ignore list with globs, classification (binary/text/language), size and extension filters, selection model with overrides, `--list` and `--explain` in the CLI.
Deliverables: CLI that lists included/excluded files with reasons.
Exit gate: ignore-behavior tests match git as the reference; performance baseline recorded.

### Phase 2: Core engine, part 2 (transform, render, write)
**Goal:** produce the snapshot file.
Tasks: encoding handling, tree-sitter integration and parser caching, comment/docstring removal for all v1 languages, whitespace/blank-line/line-number transforms, tree header, four output formats, safe fencing, streaming ordered writer, cancellation and progress.
Deliverables: CLI generates full snapshots.
Exit gate: golden-file tests pass for every language and format; memory and speed budgets met (section 9.6).

### Phase 3: Core engine, part 3 (tokens, git, config)
**Goal:** feature-complete v1 core.
Tasks: token counters and model table, heaviest-files report, git integration (changed, staged, untracked, since-ref), `.snapshot.toml` and profiles with precedence, structured warnings.
Deliverables: CLI at full v1 core parity plus fixes.
Exit gate: all core tests in section 9 pass; v3.2 parity checklist complete (section 9.9).

### Phase 4: Python library
**Goal:** installable, documented Python package.
Tasks: PyO3 bindings, high- and low-level API, helpers, progress/cancel, GIL release, type stubs, tests, docs, wheels for all platforms via CI, TestPyPI trial, then PyPI release.
Exit gate: wheel install tests pass on clean machines (section 9.7); docs examples are executed in CI.

### Phase 5: Server protocol and shared UI
**Goal:** the common brain for VS Code and desktop.
Tasks: JSON-RPC server crate, protocol spec, protocol conformance tests, shared UI components (tree, options, preview, token bar), UI design review.
Exit gate: a scripted client can drive every v1 feature through the protocol.

### Phase 6: VS Code extension
**Goal:** published extension.
Tasks: tree view, commands, webview panels, status bar, git/open-tabs commands, multi-root, remote support, packaging per platform, publish to Marketplace and Open VSX.
Exit gate: extension test suite passes in VS Code on all three OSes; manual QA checklist signed off.

### Phase 7: Desktop app
**Goal:** installable app.
Tasks: Tauri shell, reuse shared UI, drag and drop, recents, in-app default-list editor, installers, code signing plan, installer testing.
Exit gate: clean-machine install, use and uninstall pass on Windows, macOS, Linux.

### Phase 8: Hardening and release
**Goal:** production readiness.
Tasks: full production gate (section 9), security review, dependency and license audit, documentation, benchmarks page, changelog, version tags, announcement.
Exit gate: **every item in section 9.12 is checked.**

### Phase 9: v2 features (after release)
Skeleton mode, fit-to-budget, secret redaction, truncation, chunking, caching, PDF export, auto-update, watchers, async Python, notebook support.

---

## 8. How we will work together
- I write all code and explain each step in plain language. You do not need to know Rust.
- Work in small increments. After each increment you run a short command and paste the result, so we always have something proven working.
- Every increment ends with a test. If it is not tested it is not done.
- When something fails, paste the full error. I will diagnose it.
- Decisions that need your input are listed in section 11; I will not silently decide them.
- I keep a running `CHANGELOG.md` and `docs/decisions.md` so the reasons behind choices are never lost.

---

## 9. Production readiness: the complete test plan

**Rule:** the project (and each product) ships only when every item in 9.12 is satisfied. Items below are the tests that feed that checklist.

### 9.1 Test layers
| Layer | What it proves | Tooling |
|---|---|---|
| Unit tests | Each function and module behaves correctly | `cargo test`, `pytest`, UI unit tests |
| Property-based tests | Invariants hold for random input | `proptest` or equivalent |
| Golden-file tests | Output is byte-identical to approved samples | Fixtures in `testdata/` |
| Differential tests | Our ignore logic equals git's | Compare against `git check-ignore` |
| Integration tests | Full pipeline from folder to output | CLI-driven |
| Fuzz tests | No crashes on hostile input | `cargo-fuzz` on parsers/ignore/config |
| Protocol tests | Server obeys the documented protocol | Scripted JSON-RPC client |
| End-to-end UI tests | Real clicks produce real results | VS Code extension test host; Tauri WebDriver tests |
| Performance tests | Speed and memory budgets hold | Benchmarks in CI with thresholds |
| Packaging tests | Installers and wheels work on clean machines | CI matrix + clean VMs |
| Manual QA | Human judgment on UX | Checklist in 9.10 |

### 9.2 Core: discovery and ignore tests
- Empty folder, single file, deeply nested folders (depth 200), folder with 100k files.
- Root `.gitignore`, nested `.gitignore`, negation (`!keep.txt`), directory-only rules (`build/`), anchored rules (`/root.txt`), `**` patterns, escaped characters, trailing spaces, comments, CRLF ignore files.
- `.snapshotignore` overrides `.gitignore`.
- Default ignore list with wildcards (`*.log`, `.env*`) and case sensitivity per OS.
- Dot-files shown and hidden according to setting.
- Symlinks: file symlink, directory symlink, loop, broken symlink. Policy followed, no infinite loop.
- Permission denied folders and files: skipped with a warning.
- Paths: spaces, unicode, very long paths (Windows long path), mixed separators.
- Differential check: on 20+ real open-source repos, our ignore decisions equal `git check-ignore` results.
- Heavy ignored folders (`node_modules`) are not traversed (verified by counting file system calls).

### 9.3 Core: classification and filter tests
- Binary detection: PNG, ZIP, EXE, PDF, files with NUL bytes, text file with a binary-looking extension, binary with a `.txt` extension.
- Empty files, files with only whitespace.
- Size limit boundaries (exactly at limit, one byte over, zero).
- Extension toggles, case-insensitive extensions, files without extension, multiple dots (`a.test.js`).
- Include/exclude path globs and their precedence.

### 9.4 Core: selection model tests (the old-bug regression suite)
- Changing any rule (default files, default dirs, size, extension, gitignore on/off) immediately updates the effective selection both ways (turn off then on returns to the same result).
- User override include beats rule exclusion; user override exclude beats rule inclusion.
- Overrides survive rescans, profile reloads and renames of unrelated files.
- Folder partial state is computed correctly for nested trees.
- Selection serialization round-trips exactly.
- Same inputs always give the same ordered list.

### 9.5 Core: transform and output tests
Per language (all v1 languages):
- Line comments, block comments, nested-looking comments, comments inside strings (must NOT be removed), comment markers inside regex and template strings, shebang lines, license headers, doc comments, Python docstrings (module, class, function, decorated), triple-quoted strings that are not docstrings (must stay), HTML/CSS comments, Ruby heredocs (must NOT be treated as comments), PHP with mixed HTML.
- Syntax-error files: fallback to unchanged output plus a warning, never corrupted.
- Round-trip safety: for supported languages, the stripped file still parses with no new errors.
- Line numbers match the original file even after comment removal.
- Blank-line modes: keep, collapse, remove; whitespace-only lines; files ending with and without newline.
- Trailing whitespace strip on/off.
- Encodings: UTF-8, UTF-8 with BOM, UTF-16 LE/BE, Latin-1 fallback, invalid bytes. CRLF, LF and mixed endings.
- Fencing: file containing ``` and ```` and `~~~` produces valid, correctly closed output.
- Each format (Markdown, XML, text, JSON): valid per its own spec; XML escaping correct; JSON parses.
- Tree header: correct characters, ordering, excluded folders shown as such.
- Golden outputs for at least 10 fixture projects across languages.
- Determinism: running twice, and running with 1 thread vs many threads, gives byte-identical output.

### 9.6 Core: performance and resource budgets
Targets are initial; we record a baseline in Phase 1 and then lock thresholds in CI (a regression of more than 10% fails the build).
- Scan 100k-file repository (mostly ignored dirs): target under 2 seconds on a modern laptop with SSD.
- Process a 5,000-file / 500 MB-source mixed repository: target under 15 seconds, using all cores.
- Peak memory while processing: bounded (target under 300 MB for the above regardless of project size), shown by a memory test with a very large synthetic repo.
- A single huge file (for example 200 MB) is handled by the size rule without loading it.
- Time to first progress event under 200 ms.
- Cancel takes effect within 500 ms.
- Parser reuse verified (no per-file parser construction in profiles).
- Comparison benchmark against v3.2 and against comparable tools, published in docs.

### 9.7 Core: tokens, git, config tests
- Token counter: known text/token pairs for the exact tokenizers; estimates within a stated tolerance of real counts on a sample set; unicode, emoji, code, minified code.
- Model table loads, unknown model gives a clear error.
- Context-window percentage math correct, including over 100%.
- Git: clean repo, modified, staged, untracked, deleted, renamed, new branch, detached HEAD, repo with no commits, not a repo, submodule, worktree, repo root above project folder, paths with spaces/unicode, git not installed (clear message).
- Git calls use argument arrays; a path containing quotes, `&`, `;`, `$()` cannot inject commands (explicit test).
- Config: valid file, missing file, empty file, unknown keys (warning), wrong types (clear error naming the key and line), future version (clear error), precedence order verified for every layer.
- Profiles: create, update, delete, load, name collisions, special characters.

### 9.8 Core: robustness and security tests
- Fuzzing of: ignore file parser, config parser, glob engine, encoding detection, each tree-sitter query pipeline, JSON-RPC message parser. Minimum fuzz time per target before release (for example 1 hour each, no crashes).
- Malicious input: path traversal in config/profile values, extremely long lines (10 MB single line), deeply nested structures (parser stack), zip-bomb-like folders, files that change while being read, files deleted mid-run.
- Output path safety: refuses to write inside the scanned tree if that would feed back into itself (or auto-excludes its own output).
- No network access anywhere in core (verified by running tests in a network-blocked environment).
- Panics are caught at boundaries and become errors (Python exception, protocol error), never process aborts.
- Dependency audit (`cargo audit`/`cargo deny`) clean or each finding documented; license audit clean.
- No `unsafe` outside reviewed, documented blocks.

### 9.9 Parity checklist with v3.2
Every v3.2 capability must be present or deliberately replaced:
- [ ] Tree with check/partial/uncheck, select all/none, search
- [ ] Comment stripping for the 15 languages
- [ ] Blank-line modes, trailing whitespace, line numbers
- [ ] Tree header in output
- [ ] Default ignore lists (now editable and with wildcards)
- [ ] Size limit and extension toggles
- [ ] `.snapshotignore` / `.gitignore`
- [ ] Git changed-files mode and "What changed" placeholder
- [ ] Profiles
- [ ] Token estimate for 5 model families and context percentage
- [ ] Copy to clipboard
- [ ] PDF export (scheduled v2; documented as deferred)
- [ ] Background generation with log

### 9.10 Python library tests
- API: every public function and argument has a test; invalid arguments raise clear exceptions with helpful messages.
- Results equal the CLI output for the same settings (cross-check test).
- Progress callback fires in order; exceptions in callbacks are handled; cancellation stops work and returns control.
- GIL released: another Python thread runs while a build is in progress (timing test).
- Thread-safety: concurrent builds on different folders.
- Memory: repeated builds (1,000 loops) show no leak.
- Type checking passes (`mypy`/`pyright`) on the public API and on all documentation examples.
- Install tests on **clean** environments: Windows 10/11, macOS (Intel and Apple Silicon), Linux (glibc and musl where supported), each supported Python version, fresh virtualenv, `pip install` from TestPyPI wheel, import, run example, `snapshot --version`.
- No compiler present on the test machine (proves wheels are self-contained).
- Source distribution builds from scratch in CI.
- Docs examples are executed as tests.

### 9.11 Server, VS Code and desktop tests
**Protocol**
- Every request and notification has a conformance test; malformed messages return errors and do not crash the server.
- Version negotiation works; mismatched versions give a clear message.
- Server shuts down cleanly when the parent closes stdin; no orphan processes (checked on all OSes).
- Large responses (100k-file listings) are paged, not sent in one message.

**VS Code extension**
- Activates quickly (target under 300 ms to activation, no heavy work at startup).
- Tree view shows correct state and updates when rules change.
- All commands appear in Command Palette and work from keyboard.
- Explorer context menu actions work for files, folders, multi-select.
- Multi-root workspace, workspace with no folder, untrusted workspace (restricted mode behaves safely), virtual workspaces (clear message).
- Remote: WSL, SSH, Dev Containers, where the core runs next to the files.
- Settings and `.snapshot.toml` stay in sync.
- Extension host test suite passes on Windows, macOS, Linux.
- Packaging: VSIX for each platform contains the right binary; install from VSIX on a clean VS Code profile works; works offline.
- Binary missing or blocked by antivirus: clear error with a help link, no silent failure.

**Desktop app**
- Launch, open folder (dialog, drag and drop, recents), select/deselect, generate, copy, save: automated UI test per step.
- Tree stays smooth with 50k+ files (scroll frame time budget; no freezing).
- Window resize, minimize, high-DPI (100%, 150%, 200%), multi-monitor, dark/light theme.
- Keyboard-only use and screen-reader labels on all controls.
- App never freezes during generation (UI responsive test).
- Crash and error handling: user sees a clear message and can copy diagnostics.
- Installer on clean VM per OS: install, launch, use, upgrade over old version, uninstall leaves no leftovers (aside from user data, documented).
- File associations and paths with unicode/spaces work.
- Signed installers (Windows and macOS) pass OS security checks without alarming warnings, or the exception is documented.

### 9.12 Manual QA checklist (human run before each release)
- Use all three products on 5 real projects of different sizes and languages (small script, web app, C++ project, monorepo, a repo with huge generated files).
- Paste outputs into at least two real AI assistants and confirm the content is understood and nothing is missing or corrupted.
- First-run experience for a brand new user following only the README.
- Error experience: wrong folder, no permissions, disk full, output file locked, git missing.
- Accessibility pass (keyboard, contrast, zoom).
- Documentation read-through by someone who has not seen the project.

### 9.13 Cross-platform matrix (CI)
| OS | Core tests | Python wheels | VS Code ext | Desktop app |
|---|---|---|---|---|
| Windows 11 (x64) | required | required | required | required |
| Windows 10 (x64) | required | required | smoke | smoke |
| macOS (Apple Silicon) | required | required | required | required |
| macOS (Intel) | required | required | smoke | smoke |
| Linux x64 (glibc) | required | required | required | required |
| Linux ARM64 | required | best effort | best effort | best effort |
| Linux musl (Alpine) | required | best effort | n/a | n/a |

Python versions: all currently supported CPython versions at release time. Exact list fixed in Phase 0.

### 9.14 Documentation tests
- README quick start verified by script on clean machines.
- Every CLI flag documented (checked by a test that compares `--help` to docs).
- Every config key documented (checked against the schema).
- Python API reference generated from code.
- Troubleshooting page covers: git missing, antivirus blocking binary, long paths on Windows, WebView2 missing, permission errors.
- CHANGELOG present, version numbers consistent across all projects.

### 9.15 Release and operational checks
- Versioning follows semantic versioning; all packages built from one tagged commit.
- Reproducible release pipeline: tag, CI builds everything, artifacts checksummed.
- Release candidates published (TestPyPI, pre-release VSIX, beta installers) and used for at least one week.
- Rollback plan documented (how to yank a bad release).
- Issue templates, security policy (`SECURITY.md`), contribution guide and code of conduct in place.
- Telemetry: none in v1. If ever added, opt-in and documented.

### 9.16 GO / NO-GO checklist (all must be checked to ship v1)
**Correctness**
- [ ] All unit, property, golden, differential and integration tests pass on every OS in the matrix.
- [ ] Ignore decisions match git on the reference repo set.
- [ ] No known data-corruption bug (a processed file never loses code).
- [ ] The old-bug regression suite (9.4) passes.
- [ ] v3.2 parity checklist complete (9.9).

**Robustness and security**
- [ ] Fuzzing completed for the required time with no crashes.
- [ ] No panics escape to users; all failures are clear messages.
- [ ] Dependency and license audits are clean or documented.
- [ ] No network access in core; no shell string building anywhere.

**Performance**
- [ ] All budgets in 9.6 met on reference hardware; benchmark results published.
- [ ] No memory growth in repeated runs.

**Products**
- [ ] CLI, Python wheels, VS Code extension and desktop installers installed and verified on clean machines for every required OS.
- [ ] UI tests pass; manual QA checklist signed off.
- [ ] Accessibility basics verified.

**Documentation and project health**
- [ ] README, user docs, API docs, config reference and troubleshooting complete and tested.
- [ ] LICENSE, CONTRIBUTING, CODE_OF_CONDUCT, SECURITY, CHANGELOG present.
- [ ] Release candidate in public beta for at least one week with no blocking issues.
- [ ] Rollback procedure written and rehearsed.

**Sign-off**
- [ ] You (the owner) reviewed this checklist and approve the release.

---

## 10. Risks and mitigations
| Risk | Impact | Mitigation |
|---|---|---|
| You are new to Rust; only one author | Bus factor, review gaps | Heavy documentation, decision log, small tested steps, strict CI, clean code over clever code |
| Windows toolchain confusion (MSVC vs MSYS2) | Setup delays, broken builds | Phase 0 dedicated to toolchain; verify with test builds |
| Tree-sitter grammar quirks (PHP, Ruby, TSX, Kotlin, Swift) | Wrong stripping | Per-language fixtures, safe fallback, round-trip parse check |
| Token counts not exact for some models | Misleading numbers | Label exact vs estimate, data-driven model table |
| Binary blocked by antivirus on Windows | Extension/app fails | Code signing, clear error, docs |
| Cross-platform wheel/installer complexity | Release delays | CI from day one, TestPyPI and pre-release channels |
| Scope creep | Never finishing | v1/v2 split; features need core support first; gate reviews |
| Existing tools overlap (Repomix, code2prompt, gitingest and others) | Low adoption | Differentiate on accurate transforms, VS Code-native selection UI, skeleton and budget-fit (v2); re-check the landscape in Phase 0 |
| Shared UI for VS Code and Tauri hits webview differences | Rework | Keep UI components framework-light, test in both early (Phase 5 spike) |
| Dependency supply-chain risk | Security | Pin versions, audits, minimal dependencies |

---

## 11. Open decisions (need your input in Phase 0)
1. **Project name** (and PyPI / Marketplace name availability check).
2. **License**: MIT or Apache-2.0.
3. **Desktop approach**: Tauri (recommended) vs another option.
4. **Shared UI framework**: Svelte or React (I can recommend after a short comparison).
5. **Default output format**: Markdown (as v3.2) or something else.
6. **Minimum OS and Python versions** to support.
7. **Where to host**: GitHub organization or personal account.
8. **Config format**: TOML (recommended) confirmed.
9. **Windows code signing**: do you want to budget for a certificate, or ship unsigned at first?

---

## 12. Definition of done (per task, per phase)
- Code written, reviewed by running it, and covered by tests.
- Tests pass locally and in CI.
- Docs updated (user-facing and, if a decision was made, the decision log).
- Changelog entry added.
- You have run the verification command and confirmed the result.

---

## 13. Immediate next steps
1. You review this plan and answer the open decisions in section 11 (or tell me to choose).
2. Phase 0, step 1: install Visual Studio Build Tools, Rust (MSVC), Git, Node.js and Python, with me guiding you through each.
3. Create the repository and workspace skeleton, run the first "hello world" build and test.
