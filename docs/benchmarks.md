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

## Phase 2: generation (2026-10-31)

Same machine. `snapshot <dir> --stdout > /dev/null`, release build, warm cache.

| Run | Files written | Output | Time |
|---|---|---|---|
| trio-sportsbd, defaults (comments stripped) | 246 | 0.76 MB | 0.2-0.26 s (1.2 s cold) |
| trio-sportsbd, rules off (all of `node_modules`), `--keep-comments` | 42,284 | 157 MB | 4.6 s |
| `node_modules/next` only, rules off, comments stripped, 1 thread | | | 14.1 s |
| same, 12 threads, chunk 64 | | | 4.2 s |
| same, 12 threads, chunk 512 | | | 3.0-3.8 s |

Findings:
- Real projects (ignore rules on) are fast: under 0.3 s warm.
- Comment stripping dominates on huge JavaScript trees: about 2.5 MB/s per core, because each file is parsed twice (strip, then the safety re-parse). Single-thread profile over `node_modules`: 33k files, 110 MB, 45 s; 930 files fell back (syntax the grammar rejects).
- Spec target (5,000 files / 500 MB in 15 s) is not met with stripping on. Levers, in order: incremental re-parse (edit the old tree instead of a full second parse), then a parser timeout for pathological files. Tried and rejected: mimalloc (no clear gain).
- Chunk size raised from 64 to 512 (fewer stalls behind one large file). Memory bound: 512 files x 200 KB = ~100 MB of input at once.
