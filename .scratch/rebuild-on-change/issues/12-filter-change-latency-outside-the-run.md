# 12: A new Filter takes 115–440 ms to commit while the run takes 2 ms

Status: needs-triage

Found by ticket 10's probe (1M lines; the probe presses a Filter chip and waits for the first Filter pass commit; the runs are timed inside `evaluate_since` / `paint`).

**What is slow, three separate things:**
1. **Time between the press and the run is about 115–150 ms**, while the pass itself takes 1.8–2.7 ms (LEVEL = ERROR is answered from the value ids, in parallel). A new Highlight Rule: 114–120 ms to the paint commit, the paint run 1.5–2.5 ms. Pinning the rule (a toggle) takes 9 ms to the next paint, and one Filter chip press in three took 8 ms (Time, ERROR+INFO -> ERROR), so it is not a fixed delay in `view/filter_run.rs` (nothing there delays). Where the other ~120 ms goes (a layout/draw of the new Filter chip row on the UI thread, the Filter's own signals, the headless engine's idle wait) is NOT found: measure it with the probe's `timed_change`, not by reading.
2. **File order only: ERROR+INFO -> ERROR took 441 ms and 427 ms (twice), 8–123 ms in Time and Received.** The run itself was 1.5–1.8 ms, the Level lane read 20,360 rows. Nothing in the run counters explains it. (File order with the batches to the last file: 427 ms too, so it is not ticket 11's rebuild.)
3. **A Filter that lets almost every row through (ERROR + INFO, 98% of 1M) spends 137–150 ms inside the pass** (building the 1M-row RowSet and `optimize()`), and the ruler's Level lane then reads all 1,018,000 passing rows (the Highlight lane the same, 40,720 for the rule). A narrowing Filter costs 2 ms. Wide Filters are common (hide DEBUG).

**Done when:** each of the three is either explained in Comments (with a probe number) or fixed with a before/after number from `batch_cost_*`.

Probe: `batch_cost_time|received|file`, lines `Filter change, ...`, `new Highlight Rule`, `pin the rule to the ruler`; ticket 10 Comments.
