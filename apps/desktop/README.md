# Desktop app

An app for Windows, macOS and Linux for packing a project into one clean file for an AI chat, without a terminal or VS Code.

- **Open a project** with the Open folder button (Ctrl+O), by dropping a folder on the window, or from the recent list.
- **Pick files** in a checkbox tree. Every excluded item says why ("default ignore (node_modules/)", "binary", "unchecked by you"). A folder with some files in and some out shows a partly checked box. Binary, symlinked and unreadable files can't be checked, and secrets (`.env`, private keys, `.ssh/`, ...) are never shown at all.
- **See the cost** in the context gauge at the top: tokens, and how much of the model's context window they fill (amber past 80%, red past 100%). Each file shows its own token count; large files get a dot.
- **Preview** any file exactly as it will appear in the snapshot, with comments and extra blank lines already removed.
- **Search** across the whole project (Ctrl+F).
- **Generate** (Ctrl+Enter) writes `codebase_snapshot.md` in the project and opens it; **Copy** (Ctrl+Shift+C) puts the snapshot on the clipboard; **Save as…** writes it anywhere. Generation shows progress and can be cancelled (Esc); a cancelled run keeps the previous snapshot.
- **Changed files only** snapshots what git reports as changed.
- **Options**: comments, docstrings, line numbers, folder tree header, blank lines, size limit, dot-files, ignore files, profile, and an editor for the project's `.snapshotignore`.
- Light and dark themes (follows your system, or pick one), full keyboard use: arrows move and expand in the tree, Space checks, Enter previews.

All decisions come from the same engine as the `snapshot` command line and the VS Code extension; the app bundles it as `snapshot-server`.

## Build

Needs Rust (on Windows the MSVC toolchain) and Node.js. On Debian, Ubuntu and Mint also: `sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev patchelf`.

```
cd apps/desktop
npm install
npm test                 # unit tests
npm run app:build        # release build + installer
```

The installers are written to `apps/desktop/src-tauri/target/release/bundle/` (`nsis`, `dmg`, `deb`, `appimage`). Add `-- --bundles deb` to build only one kind.

For UI work, `npm run dev` serves the window at http://localhost:1420 in any browser, backed by the real engine (build it first with `cargo build -p snapshot-server`). In a browser there is no folder dialog, so the welcome screen asks for a path; `npm run app:dev` runs the real app window with hot reload.

## Manual QA checklist

1. Install, start Snapshot from the Start menu: the welcome screen appears.
2. Drop a project folder on the window: the tree loads, `node_modules` / `.git` show as excluded with a reason, the gauge shows a token count.
3. Uncheck a file: the gauge drops, its folder shows partly checked. Check it again: back to the same count.
4. Uncheck a folder, then check it again: every file returns to its previous state; ignored files inside stay out.
5. Try to check `node_modules`: a note explains the rule instead.
6. Try to check an image: the checkbox is disabled.
7. With the app open, add a `.env` and a new source file to the project in another program, then switch back to the app: the source file appears, the `.env` never does.
8. Click a source file: the preview shows it without comments; its token count matches the tree.
9. Ctrl+F, type part of a file name: matching files from any folder appear.
10. Generate: the snapshot opens in your default editor. Generate again: it does not contain itself.
11. Copy, then paste into an AI chat: the content is complete.
12. Save as… to the desktop: the file is there.
13. On a large project, Generate and press Esc: it stops and the previous snapshot is untouched.
14. Options: turn on line numbers: the preview updates. Edit .snapshotignore, add `*.md`, save: Markdown files show "ignored by .snapshotignore".
15. Turn on Changed files only in a git project: only changed files stay checked.
16. Switch theme with the button at the top right; restart the app: the choice is kept.
17. Keyboard only: Tab to the tree, use arrows, Space and Enter, Ctrl+Enter to generate.
