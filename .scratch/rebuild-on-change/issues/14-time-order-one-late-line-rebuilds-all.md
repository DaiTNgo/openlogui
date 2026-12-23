# 14: In Row Order Time, one line older than the last row rebuilds every row

Status: done (related tests pass on `claude/integ-rebuild-13-20`, 2026-12-23; numbers in `../PRD.md`). Left: the Focus, the ruler and Bookmarks still start over when rows are merged

Found by reading the code (2026-12-23). Ticket 10 measured Time as cheap because its probe grew one file only; the other stood still.

**Measured** (2026-12-23, `../rate_cost_probe.rs`: two files, 100k rows, 1,000 lines/s in all, one file 300 ms behind; test profile, no screen; two runs, the second for Received and Time only). CPU is ms per second of the whole process:

| Row Order | CPU | CPU, Filter INFO | builds from scratch/s | ms each | rows the Filter tests/s |
|---|---|---|---|---|---|
| Received | 90-97 | 100-105 | 0 | - (append 0.6) | about 990 |
| Time | 335-400 | 921-952 | 6.2 / 4.5-5.2 | 35-46 | 449,000-529,000 |
| File (ticket 11) | 365 | 1,062 | 6.2 / 4.0 | 35-37 | 396,000 |

With the files only 5 ms apart Time still made 0.7-1.2 builds a second from scratch. The cost follows the rows held, so a larger Live Window is worse.

**Why:** `Space::appended_in` (`log_core/src/space/append.rs`) returns None for the whole batch when its earliest line sorts before the last row there is. `Plan::build` then takes `Space::of_read_with`: all rows from scratch and a new lineage, with everything ticket 13 lists after it.

**When:** two or more sources that write at the same time. Each batch holds the last 150 ms of every source, and sources reach the app with different delays, so nearly every batch has a line older than the last row. It is then a full rebuild per tick. Row Order Received, the default for Live, does not have this.

A line with no time and no Parent Line in a merged Log Space (`HAS_TIME == 0 && parent_dist == 0`) does the same.

**Search on top:** a changed lineage stops the scan under way, waits 100 ms and scans from row 0. When builds follow each other faster than pause + scan, the Matches would never be written. This is from reading only: at 100k rows the probe always got its Matches. (`inflight` only protects a scan of the same lineage.) The same holds for ticket 11's File order.

**Do:** rows older than the first new line do not move. Take the rows from that place on off the end, merge them with the new ones, and append: the cost is the overlap, usually a few hundred rows. The lineage needs "the same up to row N" so 06's memory answers `Grown { from: N }` with N below the old end; what is kept by row past N (passing rows, paints, levels, Matches, row cache, selection) is cut at N first.

**Done when:** a probe with two files growing together, one 300 ms behind, adds in Time as it does in Received; the rows equal a build from scratch.

## Comments

2026-12-23, branch `claude/rebuild-14-time-7842e0`. Written only: nothing was built, tested or measured (parallel-session rule). `scripts/check_layout.sh` passes.

### Done

- `Space::appended` in Time, several files (`space/append.rs`, `merged_by_time`): rows before the first new line stay; the rows from there on come off and are merged with the new ones. Cost: the batch plus the overlap (the Filter index adds up changed columns as before).
- The order is that of the merge: by (greatest time of the file's lines so far, file, line), kept per row in `space/peaks.rs` (8 bytes a row, Live spaces in Time with several files only). The cut is found by halves. This also places a file's own out-of-order lines as a build from scratch does (the old append sorted them by time).
- From scratch still: more than a quarter of the rows **and** more than 1,024 would be merged; the first row would move; a file that had no time gets one (its old rows move); columns changed (as before).
- A line with no time and no Parent Line no longer rebuilds: it goes after every timed row.
- **"Same up to row N"**: `Space::rows_shared_with(old_lineage) -> Option<usize>`. A build that moved rows has a **new** `lineage()`, and remembers N for the last 128 lineages it was merged from. A reader that does not ask sees a new lineage and starts over. Ticket 13 can use the same call: it has only to fill `ancestors` for its cut.
- `filter/worked.rs`: `Memory::answer_over(.., shared)` answers `Grown { from }` with `from` below the rows covered. `answer` is as before (rows moved = `Again`).

### Readers of the lineage, and what each does now

| Reader | On rows merged above the end |
|---|---|
| `view/filter_run.rs` passing rows | tests from N; kept rows cut at N (`FilterPass::grown`) |
| `view/filter_run.rs` paints (`highlight/grow.rs`) | paints from N; new `base`, so the ruler's Highlight lane counts again |
| `view/grid/cache.rs` row cache (Main View and Focus Tab lists) | keeps rows below N |
| `search/actions.rs` Matches | cut at N, scan from N; a full scan under way goes on, its result is cut before it shows |
| `live/pump.rs` `keep_place` | rows below N stay; the others are looked for from N (selection, Line Selection, anchor, text selection, rows in view) |
| Levels, counts, Filter index (`log_core`) | cut and counted from N |
| `view/grid/ruler_lanes.rs` (Level and Highlight lanes) | **starts over** (needs a cut in `log_core::ruler`; tickets 17/18's files) |
| `focus/tabs.rs` Focus lines | **starts over** (ticket 16) |
| `focus/patterns.rs`, `patterns/cmds.rs` | starts over as before (works per file line) |
| `otel/` model, reader | **new model** per merge, as per rebuild before |
| `marks/bookmarks.rs`, `marks/actions.rs`, `inspector/`, `shell/title.rs`, `shell/status_bar.rs`, `bottom/actions.rs` | re-run, as on a rebuild (`follow_bookmarks` keeps Bookmarks on their lines) |

### Left

- Compile, run tests, run the probe.
- Ruler lanes and OTel model learning N.
- A new value of a column may be listed in another order than a build from scratch lists it (the same values and counts).
- File order (ticket 11) and the Live Window trim (13): unchanged.

### To run

- `log_core`: `cargo test --lib space::`, `filter::`, `live_space::`.
- `log_nsh`: `cargo nextest run --lib filter:: highlight::grow search`; GUI tests of Live keep-place; `mcp_otel`.

### To measure

`../rate_cost_probe.rs`, Time, two files, one 300 ms behind: builds from scratch/s should be 0 and CPU near Received's, with and without Filter INFO. Also the ms of one merged append against 0.6 ms, and what the ruler lanes still cost with a Filter.
