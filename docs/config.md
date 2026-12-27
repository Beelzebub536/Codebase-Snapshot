# Configuration

snapshot reads settings from up to two TOML files, then a profile, then command-line flags. Later layers win, key by key:

1. built-in defaults
2. user config: `<config dir>/snapshot/config.toml` (Windows `%APPDATA%\snapshot\config.toml`, macOS `~/Library/Application Support/snapshot/config.toml`, Linux `~/.config/snapshot/config.toml`; the `SNAPSHOT_CONFIG_DIR` environment variable replaces the folder)
3. project config: `.snapshot.toml` in the project folder (meant to be committed and shared)
4. the profile chosen with `--profile NAME` (from either file; the project's wins on a name clash)
5. command-line flags, then `--set KEY=VALUE` (any key below; the value is TOML, so strings need quotes: `--set output.keep_comments=false`, `--set 'output.format="xml"'`)
6. `[overrides]` per-path include/exclude (always decide over every rule)

Unknown keys print a warning and are ignored. A key with the wrong type is an error that names the file, key and line.

Secrets (`.env`, `*.env` and `.envrc` files, private keys, `.ssh/`, `.aws/credentials`, `.npmrc`, Terraform state, ...; the `NEVER` list in `crates/snapshot-core/src/defaults.rs`) are never scanned. No key, profile, flag or override below can include them.

## Keys

| Key | Type | Default | Meaning |
|---|---|---|---|
| `version` | integer | `1` | Schema version. Other values are an error. |
| **`[scan]`** | | | |
| `use_ignore_files` | bool | `true` | Read `.gitignore` and `.snapshotignore` |
| `include_hidden` | bool | `true` | Include dot-files and dot-folders |
| `default_ignores` | list of strings | built-in list | Gitignore-syntax patterns; replaces the built-in list (`[]` = none) |
| **`[filters]`** | | | |
| `max_size_kb` | integer | `200` | Skip larger files; `0` = no limit |
| `disabled_extensions` | list of strings | `[]` | Extensions to skip, without the dot |
| `include` | list of globs | `[]` | If set, only matching paths. `*.rs` matches at any depth, `src` covers the whole folder, `/*.md` only the project's top folder |
| `exclude` | list of globs | `[]` | Never matching paths; beats `include` |
| **`[output]`** | | | |
| `format` | `"md"`, `"xml"`, `"txt"`, `"json"` | `"md"` | Output format |
| `keep_comments` | bool | `false` | Keep comments |
| `strip_docstrings` | bool | `false` | Remove Python docstrings |
| `blank_lines` | `"keep"`, `"collapse"`, `"remove"` | `"collapse"` | Blank-line handling |
| `keep_trailing_whitespace` | bool | `false` | Keep trailing whitespace |
| `line_numbers` | bool | `false` | Prefix original line numbers |
| `tree` | bool | `true` | Folder tree at the top |
| `what_changed` | bool | `false` | Markdown: "What changed" placeholder after each file |
| `model` | string | `"gpt-4o"` | Model for token counts (see `[models]`) |
| **`[overrides]`** | | | |
| `include` | list of paths | `[]` | A file listed here is included even if a rule excludes it. A folder listed here only cancels an `exclude` above it; the rules still decide what inside it is included |
| `exclude` | list of paths | `[]` | Always exclude these; wins over `include` for the same path |
| **`[models.NAME]`** | | | Add or change a model |
| `context_window` | integer | | Tokens |
| `tokenizer` | `"o200k_base"`, `"cl100k_base"`, `"estimate"` | | Exact BPE, or an estimate |
| `chars_per_token` | number | | Required for `"estimate"` |
| **`[profiles.NAME]`** | | | Any of the sections above, applied with `--profile NAME` |

Built-in models: `gpt-4o`, `gpt-4.1`, `gpt-4` (exact), `claude`, `gemini`, `deepseek`, `llama` (estimates). Context windows are editable defaults; check them against the vendor's docs.

## Example `.snapshot.toml`

```toml
version = 1

[filters]
max_size_kb = 100
exclude = ["**/*.snap", "fixtures/**"]

[output]
format = "md"
model = "claude"

[overrides]
include = [".env.example"]
exclude = ["src/generated"]

[models.claude]
context_window = 200000
tokenizer = "estimate"
chars_per_token = 3.5

[profiles.review.output]
line_numbers = true
what_changed = true
```

`snapshot --profile review --changed` then snapshots only changed files, with line numbers and "What changed" placeholders.
