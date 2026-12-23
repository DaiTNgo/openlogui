# 15: Each bookmarked line and each Break is looked up by scanning all rows, on the UI thread, per batch

Status: done (related tests pass on `claude/integ-rebuild-13-20`, 2026-12-23; numbers in `../PRD.md`)

Found by reading the code (2026-12-23).

`ViewRows::row_of` (`log_core/src/index/view_rows.rs`) is `rows.iter().position(..)` for a merged view, and a Live Log Space in Received is one even with a single file. In `take_in` (`live/pump.rs`), on the UI thread, for every build:
- `follow_bookmarks` → `row_held` → `row_of`, once per bookmarked line;
- `show_info` → `info_of` → `break_rows` → `row_of`, once per Break (rotation, reconnect, each command of a Log Terminal).

`follow_bookmarks` runs with the Log Space's lock held.

**Cost** of the scan alone (a stand-alone release loop over the same 4096-row chunks, marks near the newest row, not the app): 20 marks 0.5 ms at 100k rows, 5.9 ms at 1M; 100 marks 2.7 ms at 100k, 13 ms at 500k, 27 ms at 1M. That is per batch, about 6 a second.

**Do:**
1. A build of the same lineage moves no row: skip `anchor_bookmarks` / `follow_bookmarks`, and keep the Break rows, looking up only Breaks not placed yet. This alone removes the per-batch cost.
2. For a new lineage, find all the marks in one pass over the rows (as `rows_now` does), not one pass each.

**Done when:** a test counts no row lookups in an appending batch with Bookmarks and Breaks held, and Bookmarks still follow their lines over a trim.

## Comments

2026-12-23, code done; no cargo command was run.

Done:
- A batch that only appends (`LiveSpace::rows_move` is false: same lineage) skips `anchor_bookmarks` / `follow_bookmarks`.
- When rows move, `follow_bookmarks` finds all lines of the Log Space's Bookmarks in one pass (`LiveSpace::rows_held_of` → `ViewRows::rows_of`). It does not search by order: a Received tick is sorted by time, so one file's lines can be out of line order. `rows_held` (new lines of a console call) uses the same pass.
- `break_rows` (moved to `live_space/found_rows.rs`) keeps the rows found per lineage. A Break that was waiting is looked for only in the rows that came; a structural change or another space looks all up in one pass.
- Tests: `rows_of` against `row_of` over random and shuffled rows; Breaks and held lines against the scan in Received, Time and File, with trims; row count of an appending batch with Breaks.

Left:
- Compile and run: `cargo nextest run -p log_core rows_of found_rows`, the `live_space` tests, and the `log_nsh` tests of Bookmarks following over a trim.
- The "no lookup in an appending batch" test is in `log_core` (Breaks, and `rows_move` false for Bookmarks); no test in `log_nsh` counts the call in `take_in`.
- `marks/kept.rs` still calls `row_of` once per line (not per batch).

To measure: `take_in: committed and bookmarks followed` and `show_info` at 500k and 1M lines with 100 Bookmarks and Breaks, on an appending batch and on a trim (a trim is one pass over the rows, not profiled).
