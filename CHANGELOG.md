# Changelog

## Unreleased
- Workspace skeleton: `snapshot-core` library and `snapshot` CLI.
- Scan: one pass over the project, ignored folders are never entered, symlinks not followed, unreadable entries become warnings.
- Ignore rules: nested `.gitignore` and `.snapshotignore` with git semantics (checked against `git check-ignore`), built-in default list in gitignore syntax.
- Classification: content-based binary detection (UTF-16 aware), language from extension.
- Selection: size, extension and glob filters plus per-path user overrides, recomputed on every call (fixes v3.2's stuck checkboxes).
- CLI: `snapshot --list` and `snapshot --explain <file>`.
- Decode: UTF-8 (with or without BOM), UTF-16 LE/BE, Latin-1 fallback with a warning; output always LF.
- Comment stripping with tree-sitter for 17 languages, optional Python docstrings; files that don't parse, or wouldn't after stripping, are left unchanged with a warning.
- Transform: blank-line modes (keep / collapse / remove), trailing whitespace, original line numbers.
- Output: Markdown (v3.2 layout, fences that adapt to content), XML, plain text, JSON; folder tree header.
- `snapshot <dir>` now generates `codebase_snapshot.<ext>` (or `--stdout`); the output file is never included in itself.
- Tokens: per-file and total counts, exact for OpenAI-family models (offline BPE), labelled estimates for Claude, Gemini, DeepSeek and Llama; context-window percentage; heaviest files. Model table is data and can be extended in config.
- Git mode: `--changed`, `--staged`, `--untracked`, `--since <ref>`; optional "What changed" placeholders.
- Config: `.snapshot.toml`, per-user config and profiles with a fixed precedence; unknown keys warn, wrong types name the key and line.
- CLI: `--model`, `--profile`, `--json` summary, `--completions`.
- `snapshot-server`: JSON-RPC 2.0 over stdio (docs/protocol.md) with folder-level tree state, explain, count, generate, progress and cancel.
- VS Code extension: Snapshot tree view with checkboxes and exclusion reasons, live token count in the status bar, generate / generate and copy / changed files / open tabs, Explorer include/exclude, settings that layer over `.snapshot.toml`. Packaged as a platform VSIX.
- Secrets (`.env` files, private keys, `.ssh/`, `.aws/credentials`, `.npmrc`, Terraform state, ...) are never scanned, listed or included, whatever the settings.
- Binary, symlinked and unreadable files can no longer be forced into a snapshot by an override.
- Server: `find`, `preview`, `profiles`, `.snapshotignore` editing, per-file token counts, `generate` can return the text.
- Desktop app (Windows): checkbox tree with reasons, search, per-file tokens and a context gauge, file preview, options and `.snapshotignore` editor, generate / copy / save with progress and cancel, light and dark themes, keyboard navigation. NSIS installer.
