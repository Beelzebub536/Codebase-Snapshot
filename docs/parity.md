# v3.2 parity checklist

Every v3.2 capability, and where it lives in v4 (spec section 9.9).

| v3.2 capability | v4 status | Where |
|---|---|---|
| Tree with check / partial / uncheck, select all / none, search | Phase 4 (VS Code tree view) | core already computes every decision; overrides are per path |
| Comment stripping for 15 languages | done, 17 languages (real Kotlin and Swift grammars) | `strip.rs` |
| Blank-line modes, trailing whitespace, line numbers | done | `transform.rs` |
| Tree header in output | done | `render.rs` |
| Default ignore lists (now editable, with wildcards) | done | `defaults.rs`, `[scan] default_ignores` |
| Size limit and extension toggles | done | `Filters`, `--max-size-kb`, `--disable-ext` |
| `.snapshotignore` / `.gitignore` | done, nested, git semantics | `ignore_rules.rs` |
| Git changed-files mode and "What changed" placeholder | done | `git.rs`, `--changed`, `--what-changed` |
| Profiles | done (load); saving from a UI in Phase 4 | `config.rs` |
| Token estimate for 5 model families and context percentage | done, exact for OpenAI family | `tokens.rs` |
| Copy to clipboard | Phase 4 (VS Code) | |
| PDF export | deferred to v2 (spec) | |
| Background generation with log | Phase 4 (VS Code progress) | |
