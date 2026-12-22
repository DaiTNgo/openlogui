# 19: Very long lines held whole; measure per-line memory at 100M lines

**Type:** research (measure, then tickets)

**Status:** needs-triage

**Blocked by:** None. Related memory: never cut MESSAGE in rows for perf.

## Question

- `indexing.rs:549-552` grows `carry` while a block has no `\n`; `file.rs:632-636` reads "one line longer than a batch" whole. `archive::MAX_UNCOMPRESSED_BYTES` is 2 GB. A 3 GB minified JSON or a binary file is read into RAM.
- Per line in RAM: `LineMeta` 16 B (`index/meta.rs:24-34`), `LineIndex` ~2.3 B, 2 B per filter column (`filter_index.rs:210`), 8 B per merged row: ~40 B/line, ~4 GB at 100M lines before any Row Cache.

## To find out

1. Measure with `footprint` on a 100M-line Space and on a 3 GB single-line file (see `project-long-line-layer-memory`).
2. Options: index a very long line as pieces (continuation) while keeping the whole line readable on demand (the stored line is never cut, only its index is chunked); pack `LineMeta` (delta `ts`, level+flags in 1 B); page cold chunks to the Index Cache.

## Answer to give

Numbers, the option chosen, follow-up tickets.
