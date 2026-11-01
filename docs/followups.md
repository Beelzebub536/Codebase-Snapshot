# Follow-ups

Minor findings from the four whole-phase reviews, deliberately not fixed yet (critical and important ones were fixed with a test each). Grouped by the phase whose review found them.

## Phase 1

- doubled path in CLI error and ignore-file warnings
- --explain through a symlinked folder says "not in the scan"
- case-insensitive matching only on Windows; git is also case-insensitive on macOS — document in decisions.md

## Phase 2

- leading whitespace left when a comment starts a line before code (`/* a */ int z;` -> ` int z;`)
- whitespace inside <pre> changes when an HTML comment is removed
- XML output lets U+FFFE/U+FFFF through (invalid XML 1.0)
- no warning for invalid bytes after a UTF-8 BOM or an odd trailing UTF-16 byte
- Markdown heading breaks for paths containing a backtick
- a leading f-string is removed as a docstring with --strip-docstrings
- -o pointing at a source file overwrites it (user asked for that path)

## Phase 3

- enum errors in config don't name the file
- bad PATH with --changed reports a git error before the folder check
- --json omits config/scan warnings, ignored with --list/--explain, errors not JSON
- nested profiles accepted silently
- scan root above a repo: message could explain --changed needs PATH inside one repo

## Phase 4

- batch arrays / non-object lines get no reply (should be -32600)
- one shared progress handler; a second concurrent generate freezes the first's progress bar
- status-bar counts are not cancelled when superseded; multi-root counts only the first folder
- relative `output` resolves against the server's cwd, not root (extension never sends it)
- duplicate request ids confuse the jobs map
- scan and git run on the reader thread, so cancel waits during a first big scan
- Explorer include on a rule-pruned folder / workspace root does nothing silently; open-tabs with no tabs gives an empty snapshot silently
- changing snapshot.serverPath does not restart the running server
- no virtualWorkspaces capability declared (no clear message in virtual workspaces)
- CLI writes the output file directly (an I/O error mid-write loses the previous snapshot); server now uses temp+rename

## Phase 5 (desktop app)

- Server: `count` still returns every file's token count in one message (20k files: hundreds of KB); page it or send only visible paths.
- Server: a cold first scan and `git` run on the reader thread, so the tree waits during the first scan of a big project.
- Preview has no size cap: a too-large file added by override is sent and drawn whole.
- Options show the built-in fallbacks, not the values `.snapshot.toml` set (e.g. `tree = false` still shows checked).
- Switching project during a generate does not cancel it; the result appears in the new project.
- Two banners when the engine dies during a generate.
- Ctrl+Enter inside the `.snapshotignore` editor starts a generate; Esc closes it and drops unsaved edits; dialogs don't trap or return focus.
- Tree: no `aria-setsize` / `aria-posinset`; after a wheel scroll `aria-activedescendant` can name an unrendered row; in search results ArrowRight on a folder does nothing visible; a rule-pruned folder can be "expanded" to an empty list.
- Dev bridge: each engine restart adds listeners that are never removed (dev only).
- Per-project settings are keyed by the raw path, so `C:\x` and `c:/x` keep separate selections.
- The `.snapshotignore` symlink refusal is untested on this machine (creating symlinks needs Developer Mode on Windows).
- The opener scope `**/*.md` etc. is unverified in the real window: if "Open" fails there, the pattern needs adjusting.
