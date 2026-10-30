# Benchmarks

## Phase 1 baseline (2026-10-30)

Machine: Intel Core i5-13420H (12 logical cores), 16 GB RAM, NVMe SSD, Windows 11. Release build. Warm file cache. Command: `snapshot <dir> --list > /dev/null`, three runs.

| Project | Mode | Entries listed | Time |
|---|---|---|---|
| chubby-cheeks | default | 7 | 9 ms |
| lectern | default | 18 | 9 ms |
| trio-sportsbd | default (`node_modules` pruned) | 255 | 21-57 ms |
| trio-sportsbd | `--no-defaults --no-ignore-files --no-size-limit` (walks `node_modules`) | 42,521 | 770-880 ms |

Spec target: 100k-file scan under 2 s. Extrapolated from the unpruned run: about 1.9 s per 100k entries, so at the limit with no margin.

Findings:
- Pruning works: the same project lists 255 entries in ~40 ms instead of 42,521 in ~800 ms.
- Printing is not the bottleneck: buffering stdout made no measurable difference (tried and reverted).
- Next lever if needed: parallel directory walk (the walk is sequential; only the content sniff is parallel).
- `~/.rustup` (hundreds of thousands of files, nothing to prune) was dropped from the baseline: the measuring script, not the tool, made it impractical. Re-measure with a direct timed run when a 100k+ fixture is set up.
