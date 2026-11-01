# Phase 5 Implementation Plan: desktop app

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Windows desktop app (installer) for people who don't live in a terminal or VS Code: open a project (dialog, drag and drop, recent list), pick files in a fast checkbox tree that explains every exclusion, see the token cost live and per file, preview what a file looks like in the snapshot, then Generate, Copy or Save.

**Architecture:** Tauri 2 shell with a Svelte 5 window. The app bundles the already-tested `snapshot-server` as a Tauri **sidecar** and talks to it with the same JSON-RPC protocol as the VS Code extension, so there is no second copy of the engine glue: the Rust side of the app is Tauri boilerplate plus plugin registration. Small server additions cover what only the desktop needs (search, preview, per-file tokens, profiles, `.snapshotignore` editing, returning text for Copy). In development the window also runs in a normal browser: a dev-only Vite plugin spawns `snapshot-server` and relays messages over Vite's own websocket, so the real UI can be clicked through and screenshotted without Tauri.

**Tech Stack:** Tauri 2 (`tauri`, plugins `shell`, `dialog`, `clipboard-manager`, `opener`), Svelte 5 + Vite + TypeScript, Vitest. NSIS installer.

**Spec:** [docs/spec.md](../spec.md) 5.5 (desktop app), 9.11 (desktop tests); [docs/decisions.md](../decisions.md); UI choices made with you: **Svelte**, **clean and calm** look.

## Where we are

| Phase | What | Status |
|---|---|---|
| 1-4 | Core, CLI, server, VS Code extension | done |
| **5** | **Desktop app** | **this plan** |
| later | macOS/Linux installers (need CI), publishing, Python library | |

## Global Constraints

- The UI never decides inclusion: every state, reason and count comes from the server. Same overrides model as the extension (`toggle()` from `extensions/vscode/src/selection.ts`, imported, not copied).
- Secrets on the NEVER list are never shown (the server never lists them).
- Sidecar only: the shell capability allows spawning exactly `binaries/snapshot-server`, nothing else. No other shell, fs or http permissions.
- Per-project state (overrides, options) and the recent-projects list (max 8) live in `localStorage`; losing it only resets the selection.
- Options use the same keys as the VS Code settings (`format`, `model`, `keepComments`, ...) so `layerFromSettings` maps them; desktop-only keys are added there: `includeHidden`, `useIgnoreFiles`, `tree`, `whatChanged`.
- Look: clean and calm (roomy rows, soft neutral palette, one accent color, one primary button), light and dark following the OS with a manual toggle, visible focus rings, all controls reachable by keyboard.
- Keyboard: `Ctrl+O` open, `Ctrl+F` search, `Ctrl+Enter` generate, `Ctrl+Shift+C` generate and copy, `Esc` cancel / close panel; tree: arrows move/expand/collapse, `Space` toggles.
- Tree performance: one folder level is fetched at a time; the visible list is virtualized (fixed row height, only rows in view are rendered), so 50k-file folders scroll smoothly.
- Windows installer only in this phase (`tauri build`, NSIS). macOS/Linux need CI.

## Review Focus

1. **Sidecar binary missing or killed while running**: a clear message and a working "Retry", no frozen spinner. Test in Task 3 (`transport_exit_rejects`).
2. **Huge folder (10k children)**: the tree renders only visible rows. Test in Task 4 (`window_slices_rows`).
3. **Search on a big project**: results capped, never blocks the server. Test in Task 1 (`find_is_capped`).
4. **Preview of a binary / too-large / never-listed file**: a reason, never raw bytes. Test in Task 1 (`preview_excluded_file_gives_reason`).
5. **Saving `.snapshotignore`**: only that one file in the root can be written; the tree reflects new rules immediately. Test in Task 1 (`ignore_file_round_trip`).

---

## File structure

```
crates/snapshot-server/src/handlers.rs   + find, preview, profiles, ignoreFile, saveIgnoreFile; count.fileTokens; generate.text
apps/desktop/
  package.json  vite.config.ts  tsconfig.json  svelte.config.js  index.html
  src/
    main.ts                 mount
    App.svelte              layout, shortcuts, drag and drop
    lib/rpc.ts              JSON-RPC client over a Transport (sidecar or dev bridge)
    lib/transport.ts        sidecarTransport() (Tauri shell) / devTransport() (Vite websocket)
    lib/tree.ts             flatten expanded nodes into rows; virtual window math
    lib/recent.ts           recent projects list
    lib/settings.ts         per-project options + overrides in localStorage
    components/Tree.svelte  Preview.svelte  Options.svelte  Toolbar.svelte  Welcome.svelte  IgnoreEditor.svelte
    styles.css              tokens for light/dark, base styles
  test/*.test.ts            vitest: tree, recent, settings, rpc
  src-tauri/
    Cargo.toml  build.rs  tauri.conf.json  capabilities/default.json  icons/  src/main.rs
    binaries/               snapshot-server-<target-triple>.exe (copied at build)
```

---

### Task 1: Server additions

**Methods** (documented in `docs/protocol.md`):
- `find {root, query, settings, limit?=200}` → `[node]` (same node shape as `children`), case-insensitive substring on the path, in scan order, at most `limit`.
- `preview {root, path, settings}` → `{included, reason?, language?, text?, tokens?}`; `text` is the file as it will appear in the snapshot (decode + transform); only for scanned text files, else `reason`.
- `profiles {root}` → `[name]` from user + project config.
- `ignoreFile {root}` → `{text}` (contents of `<root>/.snapshotignore`, `""` if missing); `saveIgnoreFile {root, text}` → `null`, writes only that file and drops the root's scan cache.
- `count` result gains `fileTokens: {path: tokens}`; `generate {text: true}` adds `text` (the whole snapshot) to the result.

Tests (`tests/protocol.rs`): `find_matches_any_depth`, `find_is_capped`, `preview_shows_transformed_text` (comments gone, tokens > 0), `preview_excluded_file_gives_reason` (binary / too large; a NEVER-listed path gives "not in the scan" error), `profiles_lists_names`, `ignore_file_round_trip` (save `*.rs` → `children` shows `.rs` files excluded by `.snapshotignore`), `count_has_file_tokens`, `generate_can_return_text`.
Commit `feat(server): find, preview, profiles, .snapshotignore editing, per-file tokens`.

### Task 2: App skeleton

Tauri 2 + Svelte 5 + Vite in `apps/desktop`; `tauri.conf.json` with `bundle.externalBin: ["binaries/snapshot-server"]`, `bundle.targets: ["nsis"]`, window 1100x720 min 800x520; capability `default.json` allowing `shell:allow-spawn` + `shell:allow-stdin-write` + `shell:allow-kill` scoped to the sidecar, `dialog:allow-open`, `dialog:allow-save`, `clipboard-manager:allow-write-text`, `opener:allow-open-path`, `opener:allow-reveal-item-in-dir`. `scripts/sidecar.js` builds the server in release mode and copies it to `src-tauri/binaries/snapshot-server-<triple>.exe` (triple from `rustc -vV`). Root `Cargo.toml` workspace excludes nothing (the Tauri crate joins the workspace as `apps/desktop/src-tauri`).
Verification: `npm run build` (vite) and `cargo build -p snapshot-desktop` succeed.
Commit `build(desktop): Tauri 2 + Svelte skeleton with the server as sidecar`.

### Task 3: RPC client and transports

```ts
// lib/transport.ts
export interface Transport { send(line: string): void; onLine(cb: (line: string) => void): void; onExit(cb: (reason: string) => void): void; close(): void }
export async function sidecarTransport(): Promise<Transport>   // @tauri-apps/plugin-shell Command.sidecar
export function devTransport(): Transport                     // import.meta.hot 'snapshot:rpc' events
// lib/rpc.ts
export class Rpc { static async connect(t: Transport): Promise<Rpc>; request<T>(method, params): Promise<T>; send<T>(method, params): {id, result}; on(method, cb); onExit(cb) }
```
`vite.config.ts` dev plugin: on `configureServer`, spawns `target/debug/snapshot-server(.exe)` once and relays lines both ways over `server.ws` (custom event `snapshot:rpc`); dev only (`apply: 'serve'`).
Tests (vitest, fake transport): `request_resolves_by_id`, `error_rejects_with_code`, `notifications_dispatch`, `transport_exit_rejects` (pending and later requests reject; `onExit` fires).
Commit `feat(desktop): JSON-RPC client over sidecar and dev transports`.

### Task 4: Tree model

```ts
// lib/tree.ts
export interface TreeNode { path: string; name: string; isDir: boolean; state: "checked" | "unchecked" | "partial"; reason?: string }
export interface Row { node: TreeNode; depth: number; expanded: boolean }
export function flatten(roots: TreeNode[], children: Map<string, TreeNode[]>, expanded: Set<string>): Row[]
export function windowOf(total: number, scrollTop: number, viewport: number, rowHeight: number, overscan?: number): { start: number; end: number }
```
Tests: `flatten_respects_expanded_and_depth`, `window_slices_rows` (10,000 rows, viewport 600, row 28 → end - start ≤ 40), `window_clamps_at_ends`; `recent.ts`: `recent_dedupes_and_caps_at_8`; `settings.ts`: `options_round_trip_per_project`.
Commit `feat(desktop): tree flattening, virtual window, recent projects, per-project settings`.

### Task 5: UI

Load the `frontend-design` skill first. Components:
- **Welcome**: big drop zone "Drop a project folder here", Open Folder button, recent projects list.
- **Toolbar** (top): app mark, project name with a switcher (recent + Open), live token pill `12.3k · 9.6% of gpt-4o` (`~` for estimates), theme toggle.
- **Tree** (left): search field; virtualized rows with indent guides, tri-state checkbox (native `indeterminate`), name, right-aligned token count or muted reason badge; heavy files (top 10 by tokens) get an accent dot; `role=tree` / `treeitem` with `aria-checked`, `aria-expanded`, arrow-key navigation, `Space` toggles. Checking a rule-pruned folder shows an inline note instead of a no-op.
- **Preview** (right): selected file's snapshot text in a monospace pane with its token count, or the reason it is excluded.
- **Bottom bar**: format and model pickers, "Changed files only" toggle, Options, primary **Generate**; after a run, a result strip: files · tokens · %, **Copy**, **Save as…**, **Open**, **Show in folder**, warnings count (click to list).
- **Options** (side sheet): comments, docstrings, blank lines, line numbers, folder tree header, what-changed, max file size, hidden files, use ignore files, profile, **Edit .snapshotignore** (IgnoreEditor: textarea + Save).
- Generation: progress bar with Cancel; errors in a dismissible banner with Retry for a dead server.
Verification: run `npm run dev` in the browser pane against `testdata/project` and a real project; click through: toggle, partial, search, preview, options change → count updates, generate, cancel; screenshot light and dark; keyboard-only pass.
Commit `feat(desktop): tree, preview, options, generate UI`.

### Task 6: Package and docs

`npm run tauri build` → NSIS installer in `apps/desktop/src-tauri/target/.../bundle/nsis/`. App icon generated with `tauri icon` from an SVG. README section, `apps/desktop/README.md` (features, build, manual QA checklist), CHANGELOG, `plan.md`.
Commit `build(desktop): Windows installer; docs`.

## Deliberately not in Phase 5

| Item | Why | When |
|---|---|---|
| macOS / Linux installers, code signing | Need CI runners and certificates | with CI |
| Auto-update | Spec v2 | v2 |
| Editing the global default ignore list | Needs comment-preserving TOML writes; `.snapshotignore` editing covers per-project rules | v1.1 |
| Saving profiles from the UI | Same TOML-writing reason | v1.1 |
| PDF export | Spec v2 | v2 |
| Automated UI tests in the real Tauri window (WebDriver) | Needs a driver download; the UI is exercised in the browser pane against the real server instead | with CI |
