# Command-line reference

```
snapshot [PATH] [options]            write PATH/codebase_snapshot.md
snapshot [PATH] --list               show what would be included, and why the rest is not
snapshot [PATH] --explain FILE       show the decision for one path
snapshot [PATH] --changed            only files git reports as changed (also --staged, --untracked, --since REF)
```

After writing, it reports the token cost and the heaviest files:

```
wrote ./codebase_snapshot.md (5 files, 16 lines, 682 bytes)
tokens: 209 (gpt-4o, exact) = 0.2% of 128,000
heaviest:
         34  src/util.py
         30  src/main.rs
```

`-m, --model NAME` picks the model (`gpt-4o`, `gpt-4.1`, `gpt-4` are counted exactly; `claude`, `gemini`, `deepseek`, `llama` are labelled estimates `~`). `--json` prints the same summary as JSON for scripts and CI. `--what-changed` adds a "What changed" placeholder after each file. `--completions bash|zsh|fish|powershell|elvish` prints a shell completion script.

Settings can live in `.snapshot.toml` (per project) and a per-user config, with named profiles (`--profile NAME`); flags override both, and `--set KEY=VALUE` can set or switch off any config key (e.g. `--set output.keep_comments=false`). See [docs/config.md](config.md).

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
| `--include GLOB` | Only include matching paths (repeatable). `*.rs` matches in every folder, `src` means the whole folder, `/*.md` only the top folder |
| `--exclude GLOB` | Exclude matching paths; beats `--include` (repeatable) |
| `--no-ignore-files` | Don't read `.gitignore` / `.snapshotignore` |
| `--no-defaults` | Don't apply the built-in ignore list (`node_modules/`, `.git/`, lock files, build folders, ...) |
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

Secrets are never included: `.env` files (`.env`, `.env.local`, `prod.env`, `.envrc`, but not `.env.example` / `.sample` / `.template`), private keys and certificates (`*.pem`, `*.key`, `id_rsa`, ...), `.ssh/`, `.aws/credentials`, `.npmrc`, `.netrc`, Terraform state and similar are left out of the scan entirely, whatever the settings. The full list is `NEVER` in [crates/snapshot-core/src/defaults.rs](../crates/snapshot-core/src/defaults.rs).

Ignore rules, highest priority first: `.snapshotignore` files, then `.gitignore` files (deeper folders win; `!pattern` re-includes), then `.git/info/exclude` and your global git ignore file, then the built-in list. In a git repository this also works from a subfolder: rules above it still apply. Exit codes: 0 ok, 1 error, 2 bad arguments.

