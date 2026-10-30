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
