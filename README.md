# snapshot

Packs a codebase into one clean text file for pasting into an AI assistant: strips comments and junk files, keeps structure and code, and reports the token cost.

Status: early development (v4 rewrite of the C++/ImGui v3.2 tool). Today it can show what would go into a snapshot and why everything else is left out; generating the file comes next.

## Build

```
cargo build --release
cargo test --workspace
```

The binary is `target/release/snapshot` (`snapshot.exe` on Windows).

## Usage

```
snapshot [PATH] [--list] [--explain FILE] [options]
```

| Option | Meaning |
|---|---|
| `--list` | Show every included file, and every excluded file or folder with the rule that excluded it (default action for now) |
| `--explain FILE` | Show the decision for one path, relative to PATH |
| `--max-size-kb N` | Skip files larger than N KB (default 200) |
| `--no-size-limit` | No size limit |
| `--disable-ext EXT` | Skip an extension, e.g. `--disable-ext json` (repeatable) |
| `--include GLOB` | Only include matching paths (repeatable) |
| `--exclude GLOB` | Exclude matching paths; beats `--include` (repeatable) |
| `--no-ignore-files` | Don't read `.gitignore` / `.snapshotignore` |
| `--no-defaults` | Don't apply the built-in ignore list (`node_modules/`, `.git/`, `.env`, lock files, ...) |
| `--no-hidden` | Exclude dot-files and dot-folders |

Examples:

```
$ snapshot . --list
excluded  .git/  default ignore (`.git/`)
included  src/main.rs
excluded  target/  ignored by .gitignore (`/target`)

1 included, 2 excluded

$ snapshot . --explain target/debug/app.exe
target/debug/app.exe: excluded: inside target/, ignored by .gitignore (`/target`)
```

Ignore rules, highest priority first: `.snapshotignore` files, then `.gitignore` files (deeper folders win; `!pattern` re-includes), then the built-in list. Exit codes: 0 ok, 1 error, 2 bad arguments.

See [docs/spec.md](docs/spec.md) for the full spec, [plan.md](plan.md) for the current phase, and [docs/decisions.md](docs/decisions.md) for decisions made so far.
