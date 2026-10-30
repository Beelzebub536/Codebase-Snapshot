# Phase 4 Implementation Plan: server + VS Code extension

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A VS Code extension with a "Snapshot" sidebar: a file tree with checkboxes that shows exactly what goes into the snapshot (and why the rest doesn't), a live token count in the status bar, and commands to generate, open, copy, snapshot changed files only, or snapshot open tabs. All logic stays in the Rust core, reached through a small JSON-RPC server.

**Architecture:** `snapshot-server` is a Rust binary speaking newline-delimited JSON-RPC 2.0 over stdio. It caches one scan per workspace folder and answers `children` (one folder level with checked/partial/unchecked state and exclusion reasons), `explain`, `count` and `generate` (on a worker thread, with progress notifications and `cancel`). The extension owns only presentation and per-workspace state: user overrides (persisted in `workspaceState`) and VS Code settings, which it sends with each request as a config layer, the same way the CLI turns flags into a layer.

**Tech Stack:** Rust (server, reusing `snapshot-core` + `serde_json`); TypeScript, VS Code API ≥ 1.85 (TreeView checkboxes), `node:test` for client tests, `@vscode/vsce` for packaging.

**Spec:** [docs/spec.md](../spec.md) sections 4.8, 5.4, 9.11; [docs/decisions.md](../decisions.md) overrides.

## Where we are

| Phase | What | Status |
|---|---|---|
| 1-3 | Core + CLI: scan, select, strip, render, tokens, git, config | done |
| **4** | **`snapshot-server` + VS Code extension** | **this plan** |
| later | Publish to Marketplace / Open VSX, Python library, desktop app | needs your accounts |

## Global Constraints

- Protocol: one JSON object per line on stdin/stdout, JSON-RPC 2.0 (`id`, `method`, `params` / `result` / `error`). Notifications have no `id`. Logs go to stderr only. Documented in `docs/protocol.md`; `protocolVersion` = 1.
- `initialize {protocolVersion}` must be the first request; another version → error `-32001` `unsupported protocol version N (server speaks 1)`.
- Malformed JSON → error `-32700` with `id: null`; unknown method → `-32601`; handler error → `-32000` with the message. A panic inside a handler becomes `-32603`, never a crash.
- The server exits when stdin closes.
- Every request that needs settings takes `params.settings`: `{ layer: <config Layer as JSON, same keys as .snapshot.toml>, overrides: {path: "include"|"exclude"}, profile?: string, git?: "changed"|"staged"|"untracked", only?: [paths] }`. Precedence: user config < `.snapshot.toml` < profile < `layer` (VS Code settings) < `overrides`.
- Scans are cached per root and per scan options; `refresh {root}` drops the cache. Selection is recomputed per request (cheap, stateless, no stuck state).
- Folder state: `checked` if every file below is included, `unchecked` if none, `partial` otherwise; a pruned folder takes its own decision. VS Code checkboxes are two-state, so partial shows as unchecked with the description `partial`.
- Checking a folder sets an override on the folder and removes overrides below it.
- Including a folder that a rule pruned (e.g. `node_modules`) is not possible in v1: the tree shows its reason and a message explains how to change the rule. (Phase 1 deferral, kept: needs on-demand scanning of pruned folders.)
- Overrides persist per workspace folder in `workspaceState`; writing them into `.snapshot.toml` is deferred (needs a comment-preserving TOML editor).
- The extension never runs anything but the server binary, found at `snapshot.serverPath` (setting) or `<extension>/bin/snapshot-server[.exe]`. Missing binary → an error message with the path it looked for.

## Review Focus

1. **Malformed / unknown / out-of-order messages**: error responses, server keeps running. Test in Task 2 (`malformed_line_gets_parse_error`, `requires_initialize`).
2. **Cancel during a long generate**: generation stops within one chunk, response is an error `cancelled`, the partial output file is removed. Test in Task 3 (`cancel_stops_generation`).
3. **Stdin closed by the parent**: the server exits, no orphan. Test in Task 2 (`exits_when_stdin_closes`).
4. **Tree state after toggling**: unchecking then rechecking a folder returns every file to its previous state. Test in Task 2 (`folder_toggle_round_trip`).
5. **Server binary missing**: clear message naming the path. Test in Task 5 (`missing_binary_message`).

---

## File structure

```
crates/snapshot-core/src/generate.rs   + Control { cancel, progress } ; generate_with()
crates/snapshot-core/src/select.rs     + relative_to() moved from the CLI (output self-exclusion)
crates/snapshot-server/                new binary crate
  src/main.rs        stdio loop, framing, dispatch, worker thread for generate/count
  src/handlers.rs    initialize, refresh, children, explain, count, generate, cancel
  tests/protocol.rs  scripted client: every method + error cases
docs/protocol.md
extensions/vscode/
  package.json  tsconfig.json  .vscodeignore  README.md
  src/client.ts      spawn server, NDJSON, requests, notifications (no vscode import: unit-testable)
  src/settings.ts    VS Code settings -> layer
  src/tree.ts        TreeDataProvider with checkboxes
  src/extension.ts   activation, commands, status bar, progress
  test/client.test.ts  node:test against the real server binary
```

---

### Task 1: Core hooks (cancel, progress, self-exclusion helper)

**Interfaces:**
```rust
// generate.rs
#[derive(Default)]
pub struct Control { pub cancel: std::sync::atomic::AtomicBool, pub progress: Option<Box<dyn Fn(usize, usize) + Send + Sync>> }
/// Like generate; checks `cancel` before each chunk (Err kind Interrupted "cancelled") and reports (done, total) after each chunk.
pub fn generate_with(scan, decisions, opts, model, out, control: &Control) -> io::Result<Summary>
// select.rs
/// `path` relative to `root` if inside it, comparing canonical paths (case, `..`).
pub fn relative_to(root: &Path, path: &Path) -> Option<String>
```
Tests: `progress_reports_each_chunk` (1 file -> one call (1,1)), `cancelled_before_start` (cancel=true -> Err Interrupted, nothing but nothing written beyond the header). CLI switches to `snapshot_core::relative_to`. Commit `feat(core): cancel and progress hooks; shared output self-exclusion`.

### Task 2: Server: protocol, tree and explain

**Methods:** `initialize {protocolVersion} -> {protocolVersion: 1, serverVersion}`, `refresh {root} -> null`, `children {root, path, settings} -> [{path, name, isDir, state, reason?}]` (path "" = root), `explain {root, path, settings} -> {included, reason?, overriddenBy?, inside?}`.
Tests (`tests/protocol.rs`, spawn `CARGO_BIN_EXE_snapshot-server`): `initialize_reports_version`, `wrong_protocol_version`, `requires_initialize`, `malformed_line_gets_parse_error`, `unknown_method`, `children_root_level` (fixture: src/a.rs, node_modules/x.js, a.log + .gitignore; root children have node_modules unchecked with reason "default ignore (`node_modules/`)", src checked), `folder_partial_state` (override exclude src/b.rs -> src partial), `folder_toggle_round_trip`, `explain_matches_cli_reason`, `exits_when_stdin_closes`.
Commit `feat(server): JSON-RPC stdio server with tree and explain`.

### Task 3: Server: count, generate, progress, cancel

**Methods:** `count {root, settings} -> {tokens, exact, model, contextWindow, percent, files}` (generates into a sink); `generate {root, settings, output?} -> summary` (output default `<root>/codebase_snapshot.<ext>`, self-excluded); notifications `progress {requestId, done, total}`; `cancel {requestId} -> null`. generate and count run on a worker thread; the loop keeps reading stdin.
Tests: `count_matches_cli`, `generate_writes_file_and_summary`, `git_changed_only`, `only_paths_open_tabs`, `progress_notifications_arrive`, `cancel_stops_generation` (fixture of ~2,000 small files; cancel right after the request; expect error "cancelled" and no output file).
Commit `feat(server): count, generate, progress and cancel`. Then write `docs/protocol.md`.

### Task 4: Extension client (TypeScript, no VS Code dependency)

`client.ts`: `class SnapshotClient { static start(binary: string, log: (s: string) => void): Promise<SnapshotClient>; request<T>(method: string, params: object): Promise<T>; onNotification(method, handler); dispose() }`. Rejects pending requests when the process exits.
Tests (`node --test`, against the built server): `initialize_and_children`, `error_response_rejects`, `exit_rejects_pending`.
Commit `feat(vscode): protocol client`.

### Task 5: Extension UI

- Activity-bar view container "Snapshot" with one tree view per workspace folder (multi-root: folders as top nodes).
- Tree items: checkbox (checked / unchecked), description = exclusion reason or `partial`, tooltip = full explanation. Checkbox change → update overrides (folder rule above) → refresh tree and token count.
- Commands (palette + view title + explorer context menu where it makes sense): `Snapshot: Generate`, `Generate and Copy`, `Generate Changed Files`, `Generate Open Tabs`, `Include in Snapshot`, `Exclude from Snapshot`, `Reset Selection`, `Refresh`, `Choose Model`.
- Settings (`contributes.configuration`, all default `null` so `.snapshot.toml` decides): `snapshot.format`, `snapshot.model`, `snapshot.keepComments`, `snapshot.stripDocstrings`, `snapshot.blankLines`, `snapshot.lineNumbers`, `snapshot.maxSizeKb`, `snapshot.serverPath`.
- Status bar: `$(symbol-numeric) 12.3k tokens · 9.6%` (`~` prefix for estimates), updated 500 ms after the last change; click = Generate.
- Generate: `window.withProgress` notification with cancel → `cancel`; on success opens the file in an editor tab; "Generate and Copy" also copies the text to the clipboard.
- `missing_binary_message`: unit-test the binary-path resolver (`resolveServerPath(setting, extensionPath, platform, exists)`) in `test/client.test.ts`.
Commit `feat(vscode): tree view, commands, status bar, settings`.

### Task 6: Package and docs

- `npm run package`: builds the server in release mode, copies it to `extensions/vscode/bin/`, runs `vsce package --target win32-x64` → `snapshot-<version>-win32-x64.vsix`.
- Extension README (features, settings, screenshots placeholder), root README section, CHANGELOG, `plan.md` status.
- Manual QA checklist in `extensions/vscode/README.md` (install VSIX, open a project, toggle, generate, copy, changed files, cancel).
Commit `build(vscode): package VSIX; docs`.

## Deliberately not in Phase 4

| Item | Why | When |
|---|---|---|
| Publishing to Marketplace / Open VSX | Needs your publisher accounts and tokens | When you are ready |
| VSIX for macOS / Linux / ARM | Needs CI on those OSes | With CI |
| Including files inside rule-pruned folders | Needs on-demand scanning | v1.1 |
| Writing overrides into `.snapshot.toml` | Needs a comment-preserving TOML editor | v1.1 |
| Auto-refresh on file changes, preview panel | Spec v2 | v2 |
| Extension-host UI tests (`@vscode/test-electron`) | Downloads a VS Code build; client + server are tested directly | with CI |
