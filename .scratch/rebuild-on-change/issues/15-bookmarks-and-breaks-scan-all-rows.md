# 15: Each bookmarked line and each Break is looked up by scanning all rows, on the UI thread, per batch

Status: needs-triage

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
