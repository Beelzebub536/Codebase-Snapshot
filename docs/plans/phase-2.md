# Phase 2 Implementation Plan: generate the snapshot

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `snapshot <dir>` writes `codebase_snapshot.md` (or `.xml` / `.txt` / `.json`): a tree header plus every selected file, decoded, with comments stripped by real parsers, whitespace cleaned, optional original line numbers, and fences that never break.

**Architecture:** Four small core modules, each a pure function: **decode** (bytes → LF text), **strip** (tree-sitter removes comment nodes, keeping every newline so original line numbers survive), **transform** (blank lines, trailing whitespace, line numbers), **render** (one file block per format). **generate** runs decode→strip→transform→render in parallel over chunks of 64 files and writes each chunk in order, so output is deterministic and memory is bounded by one chunk. The CLI picks the output path and excludes that file from its own input.

**Tech Stack:** `tree-sitter` 0.27 + 16 grammar crates, `rayon`, `serde_json` (JSON string escaping; also needed by Phase 4's JSON-RPC).

**Spec:** [docs/spec.md](../spec.md) sections 4.3 stages 4-5 and 7, 4.6, 4.9, 5.1, 9.5; [docs/decisions.md](../decisions.md) overrides.

## Where we are

| Phase | What | Status |
|---|---|---|
| 0 | Toolchain, skeleton | done |
| 1 | Scan, ignore rules, select, `--list` / `--explain` | done ([phase-1.md](phase-1.md)) |
| **2** | **Decode, strip comments, transform, 4 output formats, writer** | **this plan** |
| 3 | Tokens, git changed-files mode, `.snapshot.toml` + profiles | next |
| 4 | `snapshot-server` (JSON-RPC) + VS Code extension | |

Why now: Phase 1 decides *which* files; Phase 2 makes the actual product, the file you paste into an AI. Comment stripping is where v3.2 was slowest (parser rebuilt per file) and riskiest (could corrupt code), so the safety rules below are hard requirements.

## Global Constraints

- Output is UTF-8 with LF line endings, always (decision: no CRLF option; a pasted snapshot has no use for CRLF).
- Determinism: same files + same options = byte-identical output, including 1 thread vs many.
- Never corrupt code. Stripping falls back to the unchanged file (plus a `Warning`) when: the original parse has any error node, or the stripped text re-parses with an error. Unknown languages pass through silently.
- Stripping keeps every `\n` inside a removed range, so line N of the stripped text is line N of the original. Lines that became blank *only because* a comment was removed are dropped later by transform; lines that were already blank follow the blank-line mode.
- A removed comment between two non-whitespace characters on the same line is replaced by one space (`a/*x*/b` → `a b`), otherwise by nothing. Spaces left before a removed end-of-line comment are trimmed.
- Comment node = a named node whose kind ends in `comment` (covers `comment`, `line_comment`, `block_comment`, `multiline_comment`, `doc_comment`). Its children are not visited. A comment starting at byte 0 with `#!` (shebang) is kept.
- Python docstring = an `expression_statement` whose only named child is a `string`, and which is the first statement of a `module` or of a `block` that is the body of a `function_definition` or `class_definition` (decorated or not). Removed only when `strip_docstrings` is on.
- Parsers are created once per thread per language (`thread_local!`), never per file.
- Markdown fence = backticks, length `max(3, longest backtick run in the content + 1)`.
- Defaults: strip comments **on**, strip docstrings **off**, blank lines **collapse**, trailing whitespace **stripped**, line numbers **off**, format **markdown**, tree **on**, output `<PATH>/codebase_snapshot.<ext>` (`md`, `xml`, `txt`, `json`).
- The output file is always excluded from its own input (user override `Exclude` on its relative path when it is inside PATH).
- Code style: [CLAUDE.md](../../CLAUDE.md).

## Review Focus

1. **A file with a syntax error** (half-written code): expect the file unchanged in the output and one warning naming it. Test in Task 2 (`syntax_error_falls_back`).
2. **Comment markers inside strings, regexes, template literals, heredocs**: expect them kept. Covered by the per-language golden inputs in Task 2.
3. **A file containing ``` and ```` ``** in a Markdown snapshot: expect a longer fence so the block closes correctly. Test in Task 4 (`fence_longer_than_content`).
4. **Running the tool twice in the same folder**: expect the second output not to contain the first output. Test in Task 6 (`output_file_not_included_in_itself`).
5. **A Latin-1 or UTF-16 file**: expect readable text and, for Latin-1, a warning. Test in Task 1 (`decode_cases`).

---

## File structure

```
crates/snapshot-core/src/
  decode.rs      decode(bytes) -> (String, Option<warning text>)
  strip.rs       grammar table, thread-local parsers, strip_comments()
  transform.rs   TransformOptions, BlankLines, transform()
  render.rs      Format, fence(), tree_text(), write_header/write_file/write_footer
  generate.rs    Options, Summary, generate()
  defaults.rs    `codebase_snapshot.md` + `.txt` lines -> `codebase_snapshot.*`
crates/snapshot-cli/src/main.rs   default action = generate; new flags
testdata/
  strip/<lang>.<ext>            input with tricky comments
  strip/<lang>.expected.<ext>   approved stripped output
  project/                      small multi-language fixture project
  golden/project.{md,xml,txt,json}
```

Golden test helper (Task 2 creates it in `crates/snapshot-core/tests/common/mod.rs`):

```rust
/// Compares `actual` with the file at `testdata/<rel>`. With UPDATE_GOLDEN=1 it writes the file instead.
pub fn assert_golden(rel: &str, actual: &str)
```
Every golden file written with `UPDATE_GOLDEN=1` must be read and approved by eye before commit; a golden file is a claim of correctness, not a recording.

---

### Task 1: Decode

**Files:** Create `crates/snapshot-core/src/decode.rs`; modify `lib.rs` (`pub mod decode;`).

**Interfaces:**
- Produces: `pub fn decode(bytes: &[u8]) -> (String, Option<&'static str>)`. The second value is a warning message, only `Some("not valid UTF-8; decoded as Latin-1")`.

- [ ] **Step 1: Failing test** `decode_cases` (unit test) asserting:
  - `decode(b"a\r\nb\rc\n")` == `("a\nb\nc\n", None)`
  - `decode(b"\xEF\xBB\xBFhi")` == `("hi", None)` (BOM dropped)
  - UTF-16 LE `[0xFF,0xFE,b'h',0,b'i',0]` and BE `[0xFE,0xFF,0,b'h',0,b'i']` both == `("hi", None)`
  - `decode(b"caf\xE9")` == `("café", Some("not valid UTF-8; decoded as Latin-1"))`
- [ ] **Step 2: Run** `cargo test -p snapshot-core decode`. Expected: FAIL (not defined).
- [ ] **Step 3: Implement.** BOM checks first; UTF-16 via `char::decode_utf16` with replacement char; else `String::from_utf8`, on error map each byte to `char` (Latin-1). Then replace `\r\n` with `\n` and lone `\r` with `\n`.
- [ ] **Step 4: Run** `cargo test -p snapshot-core`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(core): decode UTF-8/BOM/UTF-16/Latin-1 with LF normalisation`

---

### Task 2: Comment and docstring stripping

**Files:** Create `crates/snapshot-core/src/strip.rs`, `testdata/strip/*`; modify `crates/snapshot-core/Cargo.toml`, `lib.rs` (`pub mod strip;`), `tests/common/mod.rs` (add `assert_golden`); test `crates/snapshot-core/tests/strip.rs`.

**Interfaces:**
- Consumes: language ids from `classify::language_for` (Phase 1).
- Produces:
  ```rust
  /// Ok(stripped) keeps the original line count. Err(message) = leave the file unchanged and warn.
  /// Unknown language -> Ok(source.to_string()).
  pub fn strip_comments(source: &str, language: &str, docstrings: bool) -> Result<String, String>
  ```

Grammar table (id → crate constant; verify the constant names against each crate's docs):
python `tree_sitter_python::LANGUAGE`, javascript `tree_sitter_javascript::LANGUAGE`, typescript `tree_sitter_typescript::LANGUAGE_TYPESCRIPT`, tsx `tree_sitter_typescript::LANGUAGE_TSX`, c `tree_sitter_c::LANGUAGE`, cpp `tree_sitter_cpp::LANGUAGE`, go, rust, java, csharp `tree_sitter_c_sharp::LANGUAGE`, css, html, bash, ruby, php `tree_sitter_php::LANGUAGE_PHP`, kotlin `tree_sitter_kotlin_ng::LANGUAGE`, swift `tree_sitter_swift::LANGUAGE`.

- [ ] **Step 1: Add crates** with `cargo add tree-sitter tree-sitter-python tree-sitter-javascript tree-sitter-typescript tree-sitter-c tree-sitter-cpp tree-sitter-go tree-sitter-rust tree-sitter-java tree-sitter-c-sharp tree-sitter-css tree-sitter-html tree-sitter-bash tree-sitter-ruby tree-sitter-php tree-sitter-kotlin-ng tree-sitter-swift -p snapshot-core`. Run `cargo build -p snapshot-core`. Expected: builds. If a grammar fails to build on MSVC or its ABI is rejected by `Parser::set_language`, drop that language to pass-through, ledger a ruling, and list it in `docs/decisions.md`.
- [ ] **Step 2: Write the failing tests** in `tests/strip.rs`:
  ```rust
  #[test] fn every_language_golden()   // for each (id, ext) in the table: strip testdata/strip/<id>.<ext> with docstrings=false; assert_golden("strip/<id>.expected.<ext>", &out); assert same line count as input
  #[test] fn python_docstrings()       // testdata/strip/python_docstrings.py with docstrings=true -> golden; module/class/def/decorated-def docstrings gone, `x = """not a docstring"""` kept
  #[test] fn syntax_error_falls_back() // strip_comments("fn main( {", "rust", false) is Err
  #[test] fn unknown_language_passes() // strip_comments("// hi", "cobol", false) == Ok("// hi")
  #[test] fn shebang_kept()            // strip_comments("#!/bin/sh\n# c\necho hi\n", "bash", false) == Ok("#!/bin/sh\n\necho hi\n")
  #[test] fn inline_block_keeps_tokens_apart() // strip_comments("int a/*x*/=1;", "c", false) == Ok("int a =1;")
  ```
  Each `<id>.<ext>` input contains: a line comment, a block comment spanning lines, an end-of-line comment, comment markers inside a string (and a regex / template literal / heredoc / raw string where the language has one), and a doc comment. PHP also has inline HTML with `<!-- -->`; HTML has `<!-- -->` and a `<script>` (script contents are raw text to the HTML grammar and stay as-is — documented limit).
- [ ] **Step 3: Run** `cargo test -p snapshot-core --test strip`. Expected: FAIL (not defined).
- [ ] **Step 4: Implement** per Global Constraints: `thread_local! { static PARSERS: RefCell<HashMap<&'static str, Parser>> }`; walk with a `TreeCursor`, collecting byte ranges of comment nodes (and docstring statements); build the output by copying kept bytes, keeping `\n`s from removed ranges, applying the one-space rule, and trimming trailing spaces/tabs on lines where an end-of-line comment was removed; re-parse the result and return `Err` if it has errors.
- [ ] **Step 5: Generate goldens** with `UPDATE_GOLDEN=1 cargo test -p snapshot-core --test strip`, then **read every `.expected.*` file** and check: all comments gone, nothing inside strings touched, code tokens intact. Fix code (not goldens) until true.
- [ ] **Step 6: Run** `cargo test -p snapshot-core`. Expected: PASS.
- [ ] **Step 7: Commit** `feat(core): tree-sitter comment and docstring stripping for 17 languages`

---

### Task 3: Transform

**Files:** Create `crates/snapshot-core/src/transform.rs`; modify `lib.rs`.

**Interfaces:**
- Consumes: `strip_comments`.
- Produces:
  ```rust
  #[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum BlankLines { Keep, Collapse, Remove }
  #[derive(Debug, Clone)]
  pub struct TransformOptions { pub strip_comments: bool, pub strip_docstrings: bool, pub blank_lines: BlankLines,
                                pub strip_trailing_whitespace: bool, pub line_numbers: bool }
  impl Default for TransformOptions // true, false, Collapse, true, false
  /// Returns the text (ends with '\n' unless empty) and a warning message if stripping fell back.
  pub fn transform(text: &str, language: Option<&str>, opts: &TransformOptions) -> (String, Option<String>)
  ```

- [ ] **Step 1: Failing unit tests**
  ```rust
  #[test] fn comment_only_lines_vanish_but_blank_lines_follow_mode() // rust "a();\n// c\n\n\nb();\n", Collapse -> "a();\n\nb();\n"; Keep -> "a();\n\n\nb();\n"; Remove -> "a();\nb();\n"
  #[test] fn line_numbers_are_original()   // rust "a();\n// c\nb();\n" with line_numbers -> "1  a();\n3  b();\n"; width pads to the original line count: 10+ lines -> " 1  "
  #[test] fn trailing_whitespace()          // "a  \n" -> "a\n" when on, unchanged when off (language None)
  #[test] fn leading_and_trailing_blank_lines_dropped() // "\n\na\n\n" -> "a\n" in Collapse and Remove; Keep keeps them
  #[test] fn fallback_warning()             // rust "fn x( {" with strip on -> text unchanged (+ '\n'), warning Some
  #[test] fn no_trailing_newline_input()    // "a" -> "a\n"; "" -> ""
  ```
- [ ] **Step 2: Run** `cargo test -p snapshot-core transform`. Expected: FAIL.
- [ ] **Step 3: Implement**: strip (if on and language known) → zip original and stripped lines with numbers → drop lines blank in stripped but not in original → trim trailing whitespace if on → apply blank mode over runs of blank lines (Collapse = max one, and none at start/end) → number with `{n:>width}  ` where width = digits of the original line count.
- [ ] **Step 4: Run** `cargo test -p snapshot-core`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(core): blank-line modes, trailing whitespace, original line numbers`

---

### Task 4: Render

**Files:** Create `crates/snapshot-core/src/render.rs`; modify `Cargo.toml` (`cargo add serde_json -p snapshot-core`), `lib.rs`.

**Interfaces:**
- Consumes: `Decision` (Phase 1).
- Produces:
  ```rust
  #[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Format { Markdown, Xml, Text, Json }
  impl Format { pub fn extension(self) -> &'static str } // "md" "xml" "txt" "json"
  pub fn fence(content: &str) -> String
  /// Included files plus excluded folders (marked " [excluded]"), drawn with ├── └── │.
  pub fn tree_text(root_name: &str, decisions: &[Decision]) -> String
  pub fn write_header(out: &mut dyn Write, format: Format, tree: Option<&str>) -> io::Result<()>
  pub fn write_file(out: &mut dyn Write, format: Format, path: &str, language: Option<&str>, content: &str, first: bool) -> io::Result<()>
  pub fn write_footer(out: &mut dyn Write, format: Format) -> io::Result<()>
  ```
  Layouts:
  - Markdown (v3.2-compatible): `# Codebase Snapshot\n\n## Structure\n\n```\n{tree}```\n\n---\n\n## Files\n\n` then per file `### `{path}`\n\n{fence}{lang}\n{content}{fence}\n\n`. Without tree: `# Codebase Snapshot\n\n## Files\n\n`.
  - XML: `<snapshot>\n<tree>{escaped tree}</tree>\n` … `<file path="{escaped}" language="{lang}">{escaped content}</file>\n` … `</snapshot>\n`. Escape `& < >` in text and also `"` in attributes.
  - Text: `{tree}\n` then per file `===== {path} =====\n{content}\n`.
  - JSON: `{"tree":…,"files":[` then `{"path":…,"language":…|null,"content":…}` comma-separated, then `]}\n`; strings via `serde_json::to_string`.

- [ ] **Step 1: Failing unit tests**
  ```rust
  #[test] fn fence_longer_than_content() // fence("a ``` b ```` c") == "`````"; fence("plain") == "```"
  #[test] fn tree_marks_excluded_dirs()   // scan fixture {src/a.rs, src/b.rs, node_modules/x.js, README.md}: tree_text("proj", ..) == "proj/\n├── node_modules/ [excluded]\n├── README.md\n└── src/\n    ├── a.rs\n    └── b.rs\n"
  #[test] fn xml_escapes()                // content "a<b && c>\"d\"" path `a"b.rs` -> contains `path="a&quot;b.rs"` and `a&lt;b &amp;&amp; c&gt;"d"`
  #[test] fn json_is_valid()              // header+2 files+footer parses with serde_json::from_str::<serde_json::Value>, files[1].content round-trips a string with quotes, newlines and backslashes
  ```
  (Tree order: same as scan order, i.e. sorted by name; included folders are drawn only if they contain an included file.)
- [ ] **Step 2: Run** `cargo test -p snapshot-core render`. Expected: FAIL.
- [ ] **Step 3: Implement** per the layouts above.
- [ ] **Step 4: Run** `cargo test -p snapshot-core`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(core): markdown, xml, text and json rendering with safe fences`

---

### Task 5: Generate (parallel, ordered, bounded)

**Files:** Create `crates/snapshot-core/src/generate.rs`, `testdata/project/**`, `testdata/golden/project.*`; modify `lib.rs`; test `crates/snapshot-core/tests/generate.rs`.

**Interfaces:**
- Consumes: `Scan`, `Decision`, `decode`, `transform`, render functions.
- Produces:
  ```rust
  #[derive(Debug, Clone)]
  pub struct Options { pub transform: TransformOptions, pub format: Format, pub tree: bool }
  impl Default for Options // TransformOptions::default(), Markdown, true
  #[derive(Debug, Default)]
  pub struct Summary { pub files: usize, pub lines: usize, pub bytes: u64, pub warnings: Vec<Warning> }
  /// Writes every included file in decision order. Unreadable files become warnings and are skipped.
  pub fn generate(scan: &Scan, decisions: &[Decision], opts: &Options, out: &mut dyn Write) -> io::Result<Summary>
  ```
  `bytes` = bytes written; `lines` = lines of file content written.

- [ ] **Step 1: Fixture** `testdata/project/`: `src/main.rs`, `src/util.py` (with a docstring), `web/app.ts`, `web/index.html`, `README.md` containing a ```` ``` ```` block, `node_modules/x.js`, `logo.png` (binary). Small (under 40 lines each), comments in each code file.
- [ ] **Step 2: Failing tests** in `tests/generate.rs`
  ```rust
  #[test] fn golden_every_format()      // scan testdata/project with defaults, select with Filters::default(), generate each Format -> assert_golden("golden/project.<ext>", ..)
  #[test] fn one_thread_equals_many()   // Markdown output inside rayon::ThreadPoolBuilder::new().num_threads(1).build().install(..) == output in the global pool
  #[test] fn summary_counts()           // files == number of included files (5), bytes == output length, warnings empty
  #[test] fn file_deleted_after_scan()  // fixture copy in tempdir; delete one included file after scan; generate succeeds, one warning naming it, file absent from output
  ```
- [ ] **Step 3: Run** `cargo test -p snapshot-core --test generate`. Expected: FAIL.
- [ ] **Step 4: Implement**: included file decisions → `chunks(64)`; each chunk `par_iter().map(read+decode+transform+render into a Vec<u8>)` collecting `(bytes, lines, warnings)`, then write the chunk's buffers in order. Header first (tree via `tree_text` with the root folder name), footer last.
- [ ] **Step 5: Goldens:** `UPDATE_GOLDEN=1`, then read all four by eye: comments gone, docstring kept (default), README's inner fence intact, `node_modules` shown as excluded, no `logo.png`.
- [ ] **Step 6: Run** `cargo test -p snapshot-core`. Expected: PASS.
- [ ] **Step 7: Commit** `feat(core): parallel ordered generate with bounded memory`

---

### Task 6: CLI generates

**Files:** Modify `crates/snapshot-cli/src/main.rs`, `crates/snapshot-core/src/defaults.rs`; test `crates/snapshot-cli/tests/cli.rs`.

**Interfaces:**
- Consumes: `generate`, `Options`, `Format`, `TransformOptions`, `BlankLines`, `Overrides`.
- New flags (existing Phase 1 flags unchanged):
  ```
  -o, --output <FILE>      default <PATH>/codebase_snapshot.<ext>
      --stdout             write to stdout instead of a file
  -f, --format <FMT>       md | xml | txt | json   (default md)
      --keep-comments
      --strip-docstrings
      --blank-lines <MODE> keep | collapse | remove (default collapse)
      --keep-trailing-whitespace
      --line-numbers
      --no-tree
  ```
  Without `--list` / `--explain` the command generates. On success it prints to stderr: `wrote <path> (<files> files, <lines> lines, <bytes> bytes)` (nothing when `--stdout`). Warnings to stderr as in Phase 1. The default ignore list's two `codebase_snapshot.*` lines become one `codebase_snapshot.*` line.

- [ ] **Step 1: Failing tests**
  ```rust
  #[test] fn generates_default_file()            // run(root, &[]) exit 0; root/codebase_snapshot.md exists and contains "### `src/main.rs`"
  #[test] fn output_file_not_included_in_itself() // run twice with -o root/out.md; second output does not contain "### `out.md`"
  #[test] fn stdout_and_format()                 // --stdout -f json: stdout parses as JSON; no file written
  #[test] fn keep_comments_flag()                // fixture main.rs has "// hello"; default output lacks it, --keep-comments has it
  ```
- [ ] **Step 2: Run** `cargo test -p snapshot-cli`. Expected: FAIL.
- [ ] **Step 3: Implement.** Map flags to `Options`; if the output path is inside PATH, add `Overrides` entry `{rel: Exclude}`; write through `BufWriter<File>`; create the file only after `select` succeeds (no empty file on error).
- [ ] **Step 4: Run** `cargo test --workspace`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(cli): generate snapshots`

---

### Task 7: Performance check, docs

- [ ] **Step 1:** Release build; time `snapshot C:\dev\trio-sportsbd --stdout > /dev/null` (bash, three runs) with defaults. Append to `docs/benchmarks.md` (files, output size, time). Spec target: 5,000 files / 500 MB in 15 s; note the measured throughput (MB/s) instead of extrapolating beyond the data.
- [ ] **Step 2:** README: replace "generating the file comes next" with generation usage and the new flags; CHANGELOG lines for decode, strip, transform, formats, generate.
- [ ] **Step 3: Run** `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings`. Expected: pass.
- [ ] **Step 4: Commit** `docs: Phase 2 usage and benchmarks`

---

## Deliberately not in Phase 2

| Item | Why not now | When |
|---|---|---|
| Progress events and cancel | Only a UI consumes them; signature change is cheap | Phase 4 (server) |
| Token counts in the summary | Phase 3 owns tokens | Phase 3 |
| "What changed" placeholders | Git mode | Phase 3 |
| Comments inside `<script>` / `<style>` in HTML | Needs language injection | v2 |
| CRLF output option | No use for a pasted snapshot | Only if asked |
| Skeleton mode, secret redaction, truncation | Spec v2 | v2 |
