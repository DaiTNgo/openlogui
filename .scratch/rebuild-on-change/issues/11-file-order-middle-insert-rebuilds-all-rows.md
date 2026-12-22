# 11: File order rebuilds every row when a batch goes to any file but the last listed

Status: needs-triage

Found by ticket 10's probe (1M lines, two files of 500,000: app.log listed first, worker.log last, Live batches of 1,000 lines).

**What is slow:** a batch of 1,000 lines takes about 190 ms to show in File order, 4x Time and Received (about 43 ms). With the batches going to the LAST listed file (worker.log: `PROBE_GROW=worker`) File order takes 43 ms, the same as Time. So ticket 01 works for what it says (only the last listed file with lines grew) and not for the other case.

**Why (read in the code, then confirmed by the probe):**
- `LiveSpace::plan` (`live/held/space.rs`) File/Auto: `file_tail_rows` returns None as soon as any file listed after the one that grew holds lines (`listed[at + 1..].iter().any(|&i| now[i] > 0)`). Then `adds` is false, `base` is None, and `Plan::build` takes the last arm `(None, File | Auto)`: `rows = listed.flat_map(0..had[f] -> pack(f, l))` (1M packed u64) and `Space::of_arrival_with(...)`, which counts, indexes and builds the levels of every row again.
- It cannot be an append: the new lines of app.log go in the MIDDLE of the rows (after app.log's last line, before worker.log's first). Every worker.log row number shifts by 1,000, so `Space::extended` (`spaces/timeline/append.rs`, which only extends `view.rows` at the end and `sp.appended` the index at the end) is not the tool, and nothing that is kept by row number stays valid.
- So in this case the Space's lineage changes every batch: the View's memory says `Again`, not `Grown`, and the Filter pass tests about 1.0M rows and the paint paints about 1.0M rows per batch (the same as before 07/08); the ruler's Level and Highlight lanes read about 82,000 / 61,000 passing rows per batch. Those runs are only 3 ms each (index-based, parallel).
- **The build is not the whole 190 ms.** Timed inside `Plan::build` (probe counter, per batch): from scratch 54 ms at 1M lines (37 ms at 200k lines), against 1.3 ms for an append in Time order. The batch still takes 192 ms at 200k lines and at 1M lines, so about 140–155 ms is NOT build and NOT Filter/paint run, does not grow with the rows held, and is close to one `live::TICK` (150 ms). Not found: a second tick needed before the rebuilt Space is shown, or UI-thread work on taking in a new lineage (`take_in`, `follow_bookmarks`, caches keyed by lineage). Find it first (time `take_in` and the computeds it wakes), before choosing an option.

**Numbers (File order, first file grows):** 1M lines: no Filter 194 ms median, Filter 192 ms, Filter + Highlight 192 ms; 200k lines: 192 / 196 / 193 ms; stream of 1,000 lines every 50 ms: 87 batches, 34 pass and paint runs of 1.1M rows each, none stopped, but the Space is rebuilt about every 190 ms so runs and rebuilds follow each other.

**Options (not decided, not done):**
1. Leave it: the rows of a middle insert do move; say in the Live picker/Row Order help that File order is cheapest when the newest file is listed last. Cheapest, and the user keeps the same rows.
2. Make the from-scratch build cheaper (54 ms at 1M, scales with N): the 1M-row `rows` vector and `of_arrival_with`; profile `of_arrival_with` against `Space::extended`.
3. Keep rows per file (Chunked view rows, one chunk per file) and number rows with an offset per file, so a middle insert moves only the offsets. Everything that holds a row number (Filter's rows, paints, Markers, Search matches, the ruler) would have to hold (file, line) or be shifted: large; the View's "Grown" logic of 06–09 would need a "Shifted(from, by)" answer. Only worth it if 1 and 2 are not enough.

**First step:** find the ~140–155 ms outside the build (it does not change with N, so options 2 and 3 would not remove it).

**Done when:** a probe with the batches going to the first of two listed files shows batch time near Time's, or the ticket records that option 1 was chosen.

Probe: `crates/log_nsh/tests/perf/batch_cost.rs`, `batch_cost_file` with and without `PROBE_GROW=worker`; see ticket 10 Comments for the table.
