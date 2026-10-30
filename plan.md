# Plan

What is being built, in what order, and where each phase's detailed plan lives. The full product spec is [docs/spec.md](docs/spec.md); [docs/decisions.md](docs/decisions.md) overrides it where they differ.

| Phase | What | Status | Detailed plan |
|---|---|---|---|
| 0 | Toolchain, workspace skeleton | done | — |
| 1 | Scan, ignore rules, select, `--list` / `--explain` | done, reviewed, fixed | [docs/plans/phase-1.md](docs/plans/phase-1.md) |
| 2 | Decode, strip comments (tree-sitter), transform, 4 output formats, writer | done, reviewed, fixed | [docs/plans/phase-2.md](docs/plans/phase-2.md) |
| 3 | Token counts, git changed-files mode, `.snapshot.toml` + profiles | done, reviewed, fixed | [docs/plans/phase-3.md](docs/plans/phase-3.md) |
| 4 | `snapshot-server` (JSON-RPC) + VS Code extension | **built; final review next** | [docs/plans/phase-4.md](docs/plans/phase-4.md) |
| next | Publish the extension (needs your publisher account), CI on macOS/Linux | | |
| later | Python library, desktop app | | |

## How each phase runs

1. Write the phase plan: exact files, function signatures, and the tests that prove each task.
2. Build task by task: failing test first, then the code, then the test passing, then a commit.
3. A fresh reviewer checks the whole phase; critical and important findings are fixed with a test each; minor ones are recorded.

## Open items carried forward

- Minor review findings from Phase 1: doubled path in some error messages; `--explain` through a symlinked folder; macOS case sensitivity differs from git (to document).
- Unix-only tests (symlink loop, permission denied) run only once CI exists.
- 100k-file performance not yet measured directly (42.5k entries: ~0.8 s, see [docs/benchmarks.md](docs/benchmarks.md)).
