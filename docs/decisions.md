# Decisions

Recorded 2026-10-30. These override docs/spec.md (the original plan) where they differ.

| # | Decision | Notes |
|---|---|---|
| 1 | Name: `snapshot` | Package names on PyPI/Marketplace get a prefix/suffix if `snapshot` is taken. Checked at publish time. |
| 2 | License: MIT | |
| 3 | Config format: TOML | |
| 4 | Default output: Markdown | Same as v3.2. |
| 5 | Code signing: unsigned at first | Revisit before desktop app. |
| 6 | Toolchain: Rust stable, MSVC target on Windows | MSYS2 gcc not used. |

## Trimmed scope (replaces spec section 2 delivery order)

1. **Core + CLI** (spec phases 1-3).
2. **VS Code extension** using the native TreeView with checkboxes (not a webview tree). Talks to the core through `snapshot-server` (JSON-RPC over stdio).
3. Later, in this order: Python library (PyO3), desktop app (Tauri, calls the core in-process).

Dropped: the shared `ui/` package between VS Code and desktop. VS Code uses native views, so only the desktop app would use it.

Release gate for v1 is a reduced version of spec section 9: golden-file tests, the 9.4 regression suite, comment-stripping safety (parse failure leaves the file unchanged; stripped output still parses), determinism, the git injection test, and CI on Windows/macOS/Linux. Clean-VM installs, long fuzz runs, the 20-repo differential test, ARM/musl, signed installers and the public beta are deferred.

"Matches git" for ignore rules means: matches `git check-ignore` on our fixture set, with known differences of the `ignore` crate documented.

## Later decisions

| Date | Decision | Notes |
|---|---|---|
| 2026-10-31 | Output is always UTF-8 with LF line endings | No CRLF option; a pasted snapshot has no use for it. |
| 2026-10-31 | Ignore-pattern matching is case-insensitive on Windows only | Known difference: git on macOS also defaults to case-insensitive (`core.ignorecase=true`); snapshot matches case-sensitively there. |
| 2026-10-31 | Total tokens = sum of per-block counts (header, each file, separators, footer) | Exact per block for exact models; BPE merges across block boundaries are not counted, so the total can differ from counting the whole file by a few tokens. |
| 2026-10-31 | Comment stripping falls back to the unchanged file on any parse error | Some valid code is rejected by a grammar (e.g. bare `&` in JSX text); those files keep their comments, with a warning. |
| 2026-10-31 | `[overrides]`: exclude wins when a path is listed in both lists | Safer default. |
| 2026-10-31 | `include` overrides apply to the exact path only; on a folder they only cancel an `exclude` above it | Rechecking a folder in the tree (or `[overrides] include = ["src"]`) must not pull in `.env`, binaries or gitignored files, nor widen git / open-tabs mode. To include a rule-excluded file, list that file. |
| 2026-11-01 | Built-in `NEVER` list for secrets, applied before every rule and not overridable | `.env` files, private keys, credentials and Terraform state are left out of the scan entirely, so the tree cannot show them and no rule, flag, config or override can include them. Examples (`.env.example` / `.sample` / `.template`) stay. |
| 2026-11-01 | Desktop app talks to the bundled `snapshot-server` (Tauri sidecar) instead of linking the core | Same JSON-RPC protocol and tested handlers as the VS Code extension; the app's Rust side is only Tauri setup. Overrides the earlier "calls the core in-process" note. |
| 2026-11-01 | Binary, symlinked and unreadable files are locked: no override can include them | They are facts about the file, not preferences; including them would put raw bytes or nothing in the snapshot. Too-large files stay overridable. |
| 2026-12-27 | Rules from outside the scanned folder apply inside a git repository | `.gitignore` files above it, `.git/info/exclude` and the global git ignore file: what git ignores must not end up in a snapshot. |
| 2026-12-27 | `--include` / `--exclude` match like gitignore | `*.rs` at any depth, `src` = everything in it, a leading `/` = top folder only. Before, `*.rs` silently matched only the top folder. |
| 2026-12-27 | Text inside strings and heredocs is never changed | Blank-line and trailing-space cleanup skip it; it is data. |
| 2026-12-27 | `*.env` and `.envrc` join the `NEVER` list; more lock files join the default ignores | |
| 2026-12-27 | Published as "Codebase Snapshot" (`codebase-snapshot`) | `snapshot` is too generic and `snapshot-core` is taken on crates.io. The command stays `snapshot`. |
