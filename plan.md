# Plan

What is being built, in what order, and where each phase's detailed plan lives. The full product spec is [docs/spec.md](docs/spec.md); [docs/decisions.md](docs/decisions.md) overrides it where they differ.

| Phase | What | Status | Detailed plan |
|---|---|---|---|
| 0 | Toolchain, workspace skeleton | done | — |
| 1 | Scan, ignore rules, select, `--list` / `--explain` | done, reviewed, fixed | [docs/plans/phase-1.md](docs/plans/phase-1.md) |
| 2 | Decode, strip comments (tree-sitter), transform, 4 output formats, writer | done, reviewed, fixed | [docs/plans/phase-2.md](docs/plans/phase-2.md) |
| 3 | Token counts, git changed-files mode, `.snapshot.toml` + profiles | done, reviewed, fixed | [docs/plans/phase-3.md](docs/plans/phase-3.md) |
| 4 | `snapshot-server` (JSON-RPC) + VS Code extension | done, reviewed, fixed | [docs/plans/phase-4.md](docs/plans/phase-4.md) |
| 5 | Desktop app (Tauri 2 + Svelte, Windows installer) | done, reviewed, fixed | [docs/plans/phase-5.md](docs/plans/phase-5.md) |
| 6 | Linux and macOS support, CI, release builds, README; bugs found by using it on real projects | done | [docs/publishing.md](docs/publishing.md) |
| next | First release: push a version tag, then the Marketplace, Open VSX and crates.io | needs the owner's accounts | [docs/publishing.md](docs/publishing.md) |
| later | Python library | | |

## How each phase runs

1. Write the phase plan: exact files, function signatures, and the tests that prove each task.
2. Build task by task: failing test first, then the code, then the test passing, then a commit.
3. A fresh reviewer checks the whole phase; critical and important findings are fixed with a test each; minor ones are recorded.

## Open items carried forward

- Minor review findings, not fixed yet: [docs/followups.md](docs/followups.md).
- The extension's UI layer (tree, commands, status bar) is checked by hand only: see the QA checklist in [extensions/vscode/README.md](extensions/vscode/README.md).
- Comment stripping on huge JavaScript trees is slower than the spec target ([docs/benchmarks.md](docs/benchmarks.md)).
