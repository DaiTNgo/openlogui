# Things that are made again on every Live batch or layout change

Status: needs-triage

Found by reading the code (2026-12-22), **not profiled**: each ticket says what to measure first.

## Findings

- **Scope itself is cheap.** `apply_scope` / `set_scope` (live/state.rs, live/held/space.rs) only change what new lines are read under; held lines stay and `rebuild` is not set. Only `widen_scope` (a file read again) rebuilds. Nothing to fix there.
- **Row building is incremental in two Row Orders only.** `Plan::build` (live/held/space.rs) calls `Space::appended` for Time and Received (one pump). File / Auto, Received with more than one pending tick, a changed alone-format, or a `rebuild` flag rebuild every row (O(all lines)) each tick.
- **Every build does `w.file.set(...)`**, and about 39 places read `w.file`. The ones that cost more than a compare are in tickets 02–03.
- **Layout handlers are mostly fine.** `on_layout` fires only when a node's frame changes (nsh-core `core/cull.rs`, `frames.rs`) and `Signal::set` ignores an equal value. The cost is during a window drag, where every frame changes: ticket 04.

## Tickets

01 Live batch rebuilds all rows in File / Auto / multi-tick Received
02 Ruler lanes and level totals count every passing row on each batch while a Filter is on
03 Scope chip is a `dynamic` rebuilt on every batch
04 Layout handlers that do work on every frame of a window drag
05 Probe first: count what runs per Live batch and per resize frame

## Second round (2026-12-23): the Focus and the Highlight lane

01–04 are in main. What is left: the View's effects in `view/filter_run.rs` read `w.file`, so every Live batch runs the Filter over all rows (`evaluate_from` already takes a `start`, always called with 0) and paints all rows; a new run cancels the one before, so a run longer than the batch gap may never commit. The Highlight lane of the ruler reads the paint of every passing row. A Live batch that only appends keeps the Space's lineage: the rows already there did not change.

06 A View remembers how far it has worked
07 Rows that pass the Filter grow by the batch
08 Row paints grow by the batch
09 Highlight lane of the ruler counts by the batch
10 Measure again after 06–09

## Third round (2026-12-23): a Log Space at 1,000 lines a second

Measured with `rate_cost_probe.rs` (copy it to `crates/log_nsh/tests/perf/rate_cost.rs` and add `mod rate_cost;` to that folder's `main.rs`). A batch that only appends, in Row Order Received, is cheap: about 10 % of a core. What is left is every case that is not an append, and what still costs all rows per batch. No screen in the probe, so the time to draw is not measured.

13 A Live Window trim reads the whole file again and makes everything from scratch
14 In Row Order Time, one line older than the last row rebuilds every row (with 11, the largest cost)
15 Bookmarks and Breaks scan all rows on the UI thread
16 The Focus's lines are made again from all passing rows
17 Smaller work on the UI thread per batch
18 The ruler makes thousands of Views a second again
19 A Search that matches most lines costs two to five times more (largest part: 16)
20 Every batch flushes the Remote Cache to disk, and the UI thread can wait for it
