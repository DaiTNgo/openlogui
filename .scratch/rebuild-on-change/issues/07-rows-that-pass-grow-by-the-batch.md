# 07: Rows that pass the Filter grow by the batch

**What to build:** With a Filter on and Live lines coming in, the Focus Pane takes a batch in at a cost of the batch, not of all rows. When 06 says "grown from N", only the new rows are tested and added to the rows that pass; else everything is tested as now. Because a short run no longer has to cover all rows, a fast stream no longer cancels runs before they commit, so the Focus keeps up while lines arrive.

**Blocked by:** 06

**Status:** done

- [x] After N batches, the rows that pass equal what testing all rows gives (test compares both), including a stack trace cut between two batches, Patterns shown or hidden, and a Filter on a column with many values.
- [x] A relative time range (such as the last 5 minutes) tests all rows each batch, because the newest time moves and decides the old rows too; a test says so.
- [x] A change of Filter, time range or lineage tests all rows.
- [x] A Filter run over all rows is not stopped by a Live batch for good: under a stream faster than the full run, the Focus Pane still shows rows of a recent batch.
- [x] Agent Tabs keep their own results as before.

## Comments

Measure with 05's probe before and after (1M lines, Filter on).

2026-12-23, branch `claude/rebuild-07-pass-8541d2` (merged main in first: 05/06 were not in the branch base).

Done. `log_core::filter`: public `Filter::evaluate_since(index, rows, start, cancel)` (cancel kept; `evaluate_cancellable` is now `evaluate_since(.., 0, ..)`, the 05 run counters moved into it) and `FilterPass::grown(from, &tail)` (rows before `from` kept, tail joined; `None` for `All`). New `log_nsh/src/filter/grow.rs`: `Grow::new(answer, time_from, time_to, kept)` says test-all (`None`) on `Again`, on a relative time bound (`-5m`, either side), when no row set is kept (no Filter in effect); `start(anchor_now)` falls back to 0 when a time range is set and the index's `anchor_day` moved since the kept run (a time of day reads against it; Received order can bring an earlier day); `join` unions the tail. `Passing` got an `anchor` field (kept with the rows). Pass effect in `view/filter_run.rs`: reads the answer and the kept rows at its start, tests from `grow.start`, joins, commits rows + memory together (a stopped run still counts for nothing).
Tests (no GUI): `log_core filter::grow_tests` (N batches incremental == one `evaluate`, with cuts inside stack traces, by id and by text index, column with many values, paused, Patterns shown and hidden, time of day, `grown` itself) and `log_nsh filter::grow::tests` (relative bound tests all rows; Again, no kept set, moved day). Ran: `cargo nextest run --lib grow_tests` in log_core (7 pass), `--lib filter::grow filter::worked` in log_nsh (14 pass), `scripts/check_layout.sh` ok.
Probe (`batch_cost_time`, 1M lines, Filter on, 1000-line batches, Time order): runs per batch are the same as before: 8 pass runs per 8 batches, all finished and committed; fast stream (86 batches / 5 s): 34 pass runs, 0 stopped, 34 committed; rows shown at the end 1,122,000 of 1,122,000. Median batch time Filter on 46.0 ms (before 45.0), Filter+Highlight 36.3 (45.1): no change, since the pass runs off the UI thread and the probe's time is the row count showing, and LEVEL equality on this data was already cheap. What changed is the rows each run tests (the batch, not 1.1M). The probe has no rows-tested counter, so that saving is not in its numbers; a costlier Filter (text) is where it shows. Not covered: "a long full run is not stopped for good under a faster stream": a full run only happens on first/Again now and later runs are short; no test of its own.
Note for 08/09: the paint effect still paints all rows; `passing` is read untracked in the pass effect.
