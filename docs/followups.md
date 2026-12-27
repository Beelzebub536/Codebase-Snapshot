# Follow-ups

Many C and C++ files that lean on macros don't parse on their own, so they keep their comments (with a warning). Stripping them safely needs a C-specific fallback.

Minor findings from the four whole-phase reviews, deliberately not fixed yet (critical and important ones were fixed with a test each). Grouped by the phase whose review found them.

## Phase 1

- doubled path in CLI error and ignore-file warnings
- case-insensitive matching only on Windows; git is also case-insensitive on macOS — document in decisions.md

## Phase 2

- leading whitespace left when a comment starts a line before code (`/* a */ int z;` -> ` int z;`)
- whitespace inside <pre> changes when an HTML comment is removed
- no warning for invalid bytes after a UTF-8 BOM or an odd trailing UTF-16 byte
- -o pointing at a source file overwrites it (user asked for that path)

## Phase 3

- enum errors in config don't name the file
- bad PATH with --changed reports a git error before the folder check
- --json omits config/scan warnings, ignored with --list/--explain, errors not JSON
- nested profiles accepted silently
- scan root above a repo: message could explain --changed needs PATH inside one repo

## Phase 4

- the status bar counts only the first folder of a multi-root workspace
- relative `output` resolves against the server's cwd, not root (extension never sends it)
- duplicate request ids confuse the jobs map
- scan and git run on the reader thread, so cancel waits during a first big scan

## Phase 5 (desktop app)

- Server: `count` still returns every file's token count in one message (20k files: hundreds of KB); page it or send only visible paths.
- Server: a cold first scan and `git` run on the reader thread, so the tree waits during the first scan of a big project.
- Options show the built-in fallbacks, not the values `.snapshot.toml` set (e.g. `tree = false` still shows checked).
- Tree: no `aria-setsize` / `aria-posinset`; after a wheel scroll `aria-activedescendant` can name an unrendered row; in search results ArrowRight on a folder does nothing visible; a rule-pruned folder can be "expanded" to an empty list.
- Dev bridge: each engine restart adds listeners that are never removed (dev only).
- Per-project settings are keyed by the raw path, so `C:\x` and `c:/x` keep separate selections.
- The opener scope `**/*.md` etc. is unverified in the real window: if "Open" fails there, the pattern needs adjusting.
