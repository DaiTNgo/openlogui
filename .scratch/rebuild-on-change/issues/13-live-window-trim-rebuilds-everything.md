# 13: A Live Window trim reads the whole file again and makes everything from scratch

Status: needs-triage

Found by reading the code (2026-12-23). 01–10 made a batch that only *appends* cheap; a trim is the case they all fall back from, and a fast Log Space trims for as long as it runs.

**Measured** (2026-12-23, `../rate_cost_probe.rs`, two files, Live Window 50,000 each, Received): 0.1-0.2 builds a second are from scratch, about 30 ms each at 100k rows, against 0.6 ms for an appending one. That time is the build alone, on the worker: indexing the file again in `pump` and what follows on the UI thread are not in it.

**When:** `LiveFile::keep_window` (`live/held/file.rs`) trims when a file holds more than 110 % of its Live Window, so once per `window / 10` new lines of that file. With the default 100,000 and 1,000 lines/s to one file: every 10 s. Each file trims on its own, so ten files at 100 lines/s each still trim about every 10 s in all. A smaller Live Window trims more often (10,000 lines: every second).

**What one trim costs:**
- `drop_oldest` → `set(Change::DropTop)` → `Self::index(self.text.source(), ..)`: the Line Index of every line still held is built again, inside `LiveSpace::pump`, so with the Log Space's lock held.
- `record` runs `arrived.retain` over every line of the Log Space.
- `rebuild = true` → `Plan::build` from scratch: rows, Filter index, levels, stats.
- A new lineage. So the Filter tests all rows, the Highlight Rules paint all rows, both ruler lanes count again, Search scans from row 0 after its 100 ms pause (`search/actions.rs`), the Focus's lines and its Find are worked out again, and the row cache is emptied.
- On the UI thread, scrolled up: `keep_place` → `rows_now` walks the rows with a hash lookup each.

**Seen as:** a hitch at a steady beat, not a constant slowness.

`.scratch/performance/issues/04-trim-without-rebuild.md` solved this for the old `log_gpui` app only (`FilterIndex::drop_rows`); log_nsh never got it.

**Do:**
1. Drop lines from the front of the Line Index instead of indexing again.
2. Give a build that only lost rows at known places the answer "shifted" beside "grown" and "again" (`filter/worked.rs`), so the passing rows, paints and Matches are cut and renumbered, not worked out again. With one file the lost rows are the first `k`; with several they are spread among the others.
3. A stopgap if 2 is large: more slack than 10 % makes trims rarer (each costs the same), for more memory.

**Done when:** in a probe that streams past the Live Window, a trimming batch costs near an appending one; rows, Filter, paints and Matches equal a build from scratch after each trim.
