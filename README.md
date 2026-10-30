# snapshot

Packs a codebase into one clean text file for pasting into an AI assistant: strips comments and junk files, keeps structure and code, and reports the token cost.

Status: early development (v4 rewrite of the C++/ImGui v3.2 tool). It generates snapshots in Markdown, XML, text or JSON and can explain every inclusion and exclusion. Token counts, git mode and config files come next.

## Build

```
cargo build --release
cargo test --workspace
```

The binary is `target/release/snapshot` (`snapshot.exe` on Windows).

## Usage

```
snapshot [PATH] [options]            write PATH/codebase_snapshot.md
snapshot [PATH] --list               show what would be included, and why the rest is not
snapshot [PATH] --explain FILE       show the decision for one path
```

Output options:

| Option | Meaning |
|---|---|
| `-o, --output FILE` | Write here instead of `PATH/codebase_snapshot.<ext>` |
| `--stdout` | Write to stdout |
| `-f, --format FMT` | `md` (default), `xml`, `txt`, `json` |
| `--keep-comments` | Don't strip comments (stripped by default with real parsers for Python, JS, TS, TSX, C, C++, Go, Rust, Java, C#, CSS, HTML, Bash, Ruby, PHP, Kotlin, Swift) |
| `--strip-docstrings` | Also remove Python docstrings |
| `--blank-lines MODE` | `keep`, `collapse` (default), `remove` |
| `--keep-trailing-whitespace` | Don't strip trailing whitespace |
| `--line-numbers` | Prefix lines with their original line number |
| `--no-tree` | Leave out the folder tree |

A file that fails to parse (a syntax error, or syntax the grammar doesn't know) is copied unchanged and reported as a warning; stripping never corrupts code.

Selection options:

| Option | Meaning |
|---|---|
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
