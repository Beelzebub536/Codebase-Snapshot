# Changelog

## Unreleased
- Workspace skeleton: `snapshot-core` library and `snapshot` CLI.
- Scan: one pass over the project, ignored folders are never entered, symlinks not followed, unreadable entries become warnings.
- Ignore rules: nested `.gitignore` and `.snapshotignore` with git semantics (checked against `git check-ignore`), built-in default list in gitignore syntax.
- Classification: content-based binary detection (UTF-16 aware), language from extension.
- Selection: size, extension and glob filters plus per-path user overrides, recomputed on every call (fixes v3.2's stuck checkboxes).
- CLI: `snapshot --list` and `snapshot --explain <file>`.
