# Codebase Snapshot for VS Code

Pack your codebase into one clean file for pasting into an AI assistant. Pick files in a tree, see what it costs in tokens, generate.

![Unchecking files in the Snapshot view, then Generate and Copy](https://raw.githubusercontent.com/Beelzebub536/Codebase-Snapshot/main/docs/media/vscode.gif)

## How to use it

1. Click the **Snapshot** icon in the bar on the left.
2. Check the files you want. The status bar shows the token count.
3. Click the copy button at the top of the view and paste into your AI chat.

Everything runs on your computer; no code is sent anywhere.

## Features

- **Snapshot view** (activity bar): every file and folder with a checkbox. What is checked is exactly what goes into the snapshot. Excluded items say why (`ignored by .gitignore (*.log)`, `default ignore (node_modules/)`, `binary`, `too large`, `user override on src`). A folder with some files in and some out shows `partial`.
- **Token count in the status bar**: `12.3k tokens · 9.6% of gpt-4o` (`~` marks an estimate), updated as you change the selection.
- **Generate** (view title, status bar or Command Palette): writes `codebase_snapshot.md` in the project, opens it, and shows a cancellable progress notification. **Generate and Copy** also puts it on the clipboard.
- **Generate Changed Files (git)** and **Generate Open Tabs**.
- **Explorer right-click**: Include in Snapshot / Exclude from Snapshot (multi-select works).
- Comments are stripped with real parsers for 17 languages; files that don't parse are kept unchanged.
- Reads `.gitignore`, `.snapshotignore` and `.snapshot.toml` (see the [settings reference](https://github.com/Beelzebub536/Codebase-Snapshot/blob/main/docs/config.md)). Multi-root workspaces are supported.

The tree follows changes on disk by itself. Secrets (`.env` files, private keys, `.ssh/`, `.aws/credentials`, `.npmrc`, ...) are not shown at all and can never be picked. Your selection is stored per workspace. Folders excluded by a rule (`node_modules`, `.git`, anything in `.gitignore`) can't be checked in the tree; change the rule to include them.

## Settings

All settings are unset by default, so `.snapshot.toml` (or the built-in default) decides.

| Setting | Meaning |
|---|---|
| `snapshot.format` | `md`, `xml`, `txt` or `json` |
| `snapshot.model` | Model for token counts (`gpt-4o`, `claude`, ...); or run **Snapshot: Choose Model** |
| `snapshot.keepComments` | Keep comments |
| `snapshot.stripDocstrings` | Remove Python docstrings |
| `snapshot.blankLines` | `keep`, `collapse` or `remove` |
| `snapshot.lineNumbers` | Prefix original line numbers |
| `snapshot.maxSizeKb` | Skip larger files (`0` = no limit) |
| `snapshot.serverPath` | Use a different `snapshot-server` binary |

## Build and install locally

```
cd extensions/vscode
npm install
npm test
npm run package          # builds the Rust server, bundles it, writes codebase-snapshot-<platform>-<version>.vsix
code --install-extension codebase-snapshot-linux-x64-0.1.0.vsix
```

## Manual QA checklist

1. Install the VSIX, open a real project, open the Snapshot view: tree appears, `node_modules` / `.git` show as excluded with a reason.
2. Uncheck a file: status bar token count drops; the parent folder shows `partial`. Recheck: back to the previous count.
3. Uncheck a folder, then check it again: every file returns to its previous state.
4. Generate: progress notification, `codebase_snapshot.md` opens, comments are gone, the tree header is at the top.
5. Generate again: the snapshot does not contain itself.
6. Generate and Copy: paste into an AI chat; content is complete.
7. Change a file and run Generate Changed Files: only changed files are in the output.
8. Open two tabs and run Generate Open Tabs: only those two files.
9. Start Generate on a large project and press Cancel: generation stops, no half-written file is left.
10. Set `snapshot.model` to `claude`: the count shows `~` (estimate).
11. Right-click a file in the Explorer → Exclude from Snapshot: it is unchecked in the tree.
12. Rename `bin/snapshot-server.exe` and reload: a clear error names the missing path.
