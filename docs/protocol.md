# snapshot-server protocol (version 1)

`snapshot-server` speaks JSON-RPC 2.0 over stdio: **one JSON object per line** in both directions. Logs go to stderr. The server exits when stdin closes, after running `count`/`generate` jobs have answered. Used by the VS Code extension; any client can drive it.

## Lifecycle

1. Client starts `snapshot-server` with piped stdin/stdout.
2. First request must be `initialize`; anything else first gets error `-32002`.
3. Requests with an `id` get exactly one response with the same `id`. Messages without an `id` are notifications.

## Errors

| Code | Meaning |
|---|---|
| -32700 | Line is not valid JSON (`id` is `null`) |
| -32600 | Request is missing something required (e.g. `generate` without `id`) |
| -32601 | Unknown method |
| -32602 | Missing or wrong-typed parameter |
| -32603 | Internal error (a bug; the server keeps running) |
| -32000 | Request failed: message says why (bad settings, unreadable folder, git error, `cancelled`) |
| -32001 | Unsupported protocol version |
| -32002 | `initialize` not sent yet |

## Settings

Most requests take `params.settings` (all fields optional):

```json
{
  "layer": { "output": { "format": "md", "model": "claude" }, "filters": { "max_size_kb": 100 } },
  "overrides": { "src/generated": "exclude", "a.log": "include" },
  "profile": "review",
  "git": "changed",
  "only": ["src/a.rs", "src/b.rs"]
}
```

- `layer`: same keys as `.snapshot.toml` (see [config.md](config.md)), applied above the user config, the project config and the profile.
- `overrides`: per-path decisions, highest priority. `exclude` covers everything below the path; `include` on a file beats its rule, `include` on a folder only cancels an `exclude` above it (so checking a folder never pulls in ignored files).
- `git`: `"changed"`, `"staged"` or `"untracked"`.
- `only`: restrict to these paths (e.g. open editor tabs); combined with `git` as an intersection.

## Methods

### `initialize {protocolVersion: 1}` → `{protocolVersion: 1, serverVersion}`

### `refresh {root}` → `null`
Drops cached scans of `root` (call after files change).

### `children {root, path, settings}` → `[node]`
One folder level; `path` `""` is the root. Each node:
`{path, name, isDir, state: "checked" | "unchecked" | "partial", reason?, locked}`; `locked` is true for binary, symlinked or unreadable entries, which no override can include. `reason` is the human explanation (`"default ignore (`node_modules/`)"`, `"user override on src (rule: ...)"`). A folder is `partial` when some files below it are included and some not.

### `explain {root, path, settings}` → `{included, reason?, overriddenBy?, inside?}`
`inside` is set when the path lies in an excluded folder that was not scanned.

### `find {root, query, settings, limit?}` → `[node]`
Entries at any depth whose path contains `query` (case-insensitive), in scan order, at most `limit` (default 200). Same node shape as `children`.

### `preview {root, path, settings}` → `{included, reason?, language?, text?, tokens?}`
For an included file: `text` is the file exactly as it will appear in the snapshot (decoded, comments stripped, whitespace rules applied) and `tokens` its count. Otherwise only `reason`. Secrets on the never-list give the error "not in the scan".

### `profiles {root}` → `[name]`
Profile names from the user config and `.snapshot.toml`.

### `ignoreFile {root}` → `{text}` / `saveIgnoreFile {root, text}` → `null`
Read or write `<root>/.snapshotignore` (only that file; refused if it is a symlink). Saving drops the cached scan so the next request applies the new rules.

### `count {root, settings}` → summary (no `output`)
Runs the full pipeline without writing; for live token counts. Uses the cached scan (cheap enough to call after every click); call `refresh` when files may have changed.

### `generate {root, settings, output?}` → summary
Rescans the project, then writes the snapshot to `output` (default `<root>/codebase_snapshot.<ext>`); the output file is never part of its own input. With `text: true` and no `output`, nothing is written: the snapshot comes back only as `text` (for Copy). On error or cancel, a partial file is removed.

Summary: `{output, files, lines, bytes, tokens, exact, model, contextWindow, percent, heaviest: [{path, tokens}] (top 10), fileTokens: {path: tokens}, warnings: [{path, message}]}`. With `text: true`, `generate` also returns `text`: the whole snapshot.

### `cancel {requestId}` → `null`
Cancels a running `count` or `generate`; that request then fails with message `cancelled`. Unknown or finished ids are ignored.

## Notifications (server → client)

### `progress {requestId, done, total}`
Sent during `count` and `generate` after each batch of files.
