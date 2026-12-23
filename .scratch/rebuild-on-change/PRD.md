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

### After 14-20 (2026-12-23, `claude/integ-rebuild-13-20`)

`rate_cost_probe.rs` on main and on the branch, one after the other on the same machine (load 8-10, one run each). CPU of the whole process, ms per second:

| Phase | Received, before | after | Time, one file 300 ms late, before | after |
|---|---|---|---|---|
| Plain | 94 | 122 | 340 | 162 |
| Filter INFO | 162 | 107 | 507 | 195 |
| Search `api` | 302 | 172 | 724 | 277 |
| To the trim | 338 | 118 | 728 | 220 |

- Time: builds from scratch 6.4 a second before, 0 after (0.1-0.2 with trims); rows the Filter tests 689,000 a second before, 1,200 after.
- Ruler, Level lane: about 2,450 Views a second before, 370 after.
- Search phase, Received, sampled for 4 s: the UI thread waited about 110 ms for the lock before, 0 after; the flush took 325 samples before, 11 after.
- Received, plain, came out higher (94 to 122) in this one run. Earlier runs of the old code gave 90, 97 and 125, so it is within the noise seen; not looked into further.

### After 13 (steps a, b), the Filter columns of 17, and 21 (2026-12-23, `claude/integ-rebuild-13-20`)

The same probe on main (181fec83) and on the branch, two runs each, one at a time (load 8-15). CPU, ms per second, both runs:

| Phase | Received, main | branch | Time, one file 300 ms late, main | branch |
|---|---|---|---|---|
| Plain | 75, 72 | 77, 72 | 152, 152 | 153, 107 |
| Filter INFO | 77, 75 | 82, 77 | 237, 187 | 180, 137 |
| Search `api` | 125, 127 | 92, 87 | 279, 180 | 177, 140 |
| To the trim | 86, 82 | 62, 57 | 249, 158 | 167, 131 |

- Received: the two runs agree. Time: they differ by up to a third, so read those as a direction, not a number.
- Time with a Filter: the Level lane was made 13.5 times a second, now 0.
- A build after a trim is still from scratch, about 28 ms, off the UI thread: step c of ticket 13 is only a design.
- Not measured: how long a trim holds the lock, drawing on a real screen, the Cloud PC.
