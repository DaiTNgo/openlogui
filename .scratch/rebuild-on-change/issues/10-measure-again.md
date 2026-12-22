# 10: Measure again after 06–09

**What to build:** Run 05's probe again on a space of about 1M lines, with a Filter on and Highlight Rules in force, under a fast Live stream and a Filter change. Put before/after numbers under `## Comments`: batch time, time to a new Filter, how often runs were stopped before they commit. Say what is still slow, if anything, and open a ticket for it.

**Blocked by:** 09 (and 01–04 in main)

**Status:** done

- [x] The table is in Comments, with the commands used (as tests, never `cargo build`).
- [x] Batch time does not grow with the number of rows held, for Received and Time; File order only when the batches go to the last listed file (ticket 11).
- [x] Any remaining cost has its own ticket.

## Comments

2026-12-23, branch `claude/rebuild-10-measure-70b230` (merged main in first; commits 1c21e190, 7c82c3a9). 1,000,000 lines = two files of 500,000, FakeRemote, headless, Filter LEVEL = ERROR (every 50th line), Highlight Rule `LEVEL = ERROR` pinned to the ruler, batches of 1,000 lines to app.log (the first listed file), 8 batches per cell (after a warm-up one).

**What is counted now (test builds only, `testing` feature):** `log_core::filter::run_probe` (rows asked of the Filter pass `len - start`, ns inside `evaluate_since`), `highlight::paint::paint_from` (rows painted `len - from`, ns inside), `log_core::ruler::lane_probe` (rows read by `PassLevels` / `PassHits`), `live::held::Plan::build` (ns inside, appended vs from scratch); read by `diagnostics::probe::take_runs()`. Rows count what the run was asked, also when it was stopped (none was).

**Commands** (from `crates/log_nsh`; as tests, never `cargo build`):

```sh
../../scripts/agent-cargo.sh cargo nextest run --features testing --test perf --run-ignored all --no-capture batch_cost_time
../../scripts/agent-cargo.sh cargo nextest run --features testing --test perf --run-ignored all --no-capture batch_cost_received
../../scripts/agent-cargo.sh cargo nextest run --features testing --test perf --run-ignored all --no-capture batch_cost_file
PROBE_GROW=worker ../../scripts/agent-cargo.sh cargo nextest run --features testing --test perf --run-ignored all --no-capture batch_cost_file   # batches to the LAST listed file
PROBE_LINES=200000 ...   # size
```

(The task text says `cargo nextest run --test perf --run-ignored all <name>`; `--features testing` is needed for the counters, and `--no-capture` to see the lines.)

**Before** = commit `228a066e` (05's probe merged, 06–09 not) with only the counter diff applied (a detached worktree, removed after), same test file. Before's Highlight-lane rows are not counted there (no `PassHits`: it read the paint of every passing row, as 09 says); Level lane was already by the batch (02).

### (a) Per Live batch, Filter + Highlight on (median of 8; rows tested / painted per batch; ms inside the runs per batch)

| Row Order | batch time median ms, before → after | pass rows, before → after | paint rows, before → after | pass ms, before → after | paint ms, before → after | Level lane rows | Highlight lane rows, after |
|---|---|---|---|---|---|---|---|
| Time | 43.3 → 44.6 | 1,023,500 → 1,000 | 1,023,500 → 1,000 | 3.35 → 0.02 | 3.88 → 0.01 | 20 → 20 | 20 |
| Received | 44.6 → 44.0 | 1,023,500 → 1,000 | 1,023,500 → 1,000 | 2.37 → 0.02 | 2.66 → 0.01 | 20 → 20 | 20 |
| File, batches to the first file | 189.5 → 191.9 | 1,023,500 → 1,023,500 | 1,023,500 → 1,023,500 | 2.81 → 3.14 | 3.26 → 3.78 | 81,820 → 81,820 | 61,370 |
| File, batches to the LAST file (`PROBE_GROW=worker`) | (not run) → 43.0 | – → 1,000 | – → 1,000 | – → 0.03 | – → 0.03 | – → 20 | 20 |

Same table with Filter only (Time, after): 1,000 rows in 0.02 ms, Level lane 20. With no Filter no pass runs. Highlight only (Time): paint 1,000 rows in 0.02 ms (before 1,210,500 rows in 2.45 ms).

**Relative time range `-15m` on top (must test all rows):** pass rows 1,117,500–1,119,500 per batch in 1.9–2.2 ms in every order, before and after (the same: it still tests everything, as 07 says). Paint: 1,117,500 → 1,000 rows (the range does not change paints). Lanes (after): Level 10,800 rows per batch and Highlight about 5,400 (a relative range counts the passing rows afresh by design, 02/09); about 2 ms of work each, not a cost.

### (b) Fast stream, 1,000 lines every 50 ms for 5 s, Filter + Highlight (85–87 batches)

| Row Order | pass / paint runs started / stopped / committed | rows per run, before → after | ms inside a run, before → after | rows shown at the end of the stream (after) |
|---|---|---|---|---|
| Time | 34 / 0 / 34 (both) | 1.1M → about 2,500 (a run takes the 2–3 batches that came meanwhile: 85,000 rows in 34 runs) | 3.4 → 0.02 | 1,112,000 of 1,112,000 |
| Received | 34 / 0 / 34 | 1.1M → about 2,500 | 2.7 → 0.02 | 1,112,000 of 1,113,000 |
| File, first file | 34 / 0 / 34 | 1.1M → 1.1M | 2.9 → 2.1 | 1,113,000 of 1,114,000 |
| File, last file | 34 / 0 / 34 | – → about 2,500 | – → 0.02 | 1,113,000 of 1,113,000 |

Stopped before commit: 0 in every run, before and after (this Filter is answered from the value ids; a text Filter or a slower machine would show stops; the counters are there). With `-15m` in the stream: rows per run about 1.1M in Time/Received before and after (tests all), 34 runs, 0 stopped.

### (c) A new Filter / rule (time from the press to the first commit; ms inside the run), 1M lines, Time order (Received and File within noise, except where marked)

| Change | press to commit before → after | pass or paint rows | ms inside the run before → after |
|---|---|---|---|
| none → ERROR | 154 → 135–155 | 1,009,000 | 2.7 → 1.8 |
| ERROR → ERROR + INFO (98% pass) | 145 → 144 | 1,018,000 | 139 → 138 |
| ERROR + INFO → ERROR | 8.5 → 8–116 | 1,018,000 | 1.4 → 1.5 |
| new Highlight Rule | 114 → 120 | 1,018,000 (paint) | 2.5 → 1.5 |
| pin the rule to the ruler | 9.6 → 9 | 1,018,000 (paint); Highlight lane reads 40,720 | 2.2 → 1.8 |

File order: ERROR + INFO → ERROR took 427–441 ms (three runs), run 1.5–1.8 ms. Nothing changed for a Filter change (06–09 are for Live batches, not meant to).

### What the numbers say

- **The saving is where 06–09 said: rows per run.** The Filter pass and the paint went from about 1.0M rows to 1,000 per batch (Time, Received, File when the last file grows), a 1000x cut; the Highlight lane reads 20 rows instead of the paint of every passing row. 
- **It is not visible in batch time**, and could not have been: the runs took 2.4–3.9 ms before (index based and parallel across the cores; LEVEL equality never reads text), so 1M rows was never what the 43 ms was made of. The floor of about 43 ms is the same with no Filter and no Highlight (43.6 ms), so it is the pump/poll and the append (`Plan::build` adds in 1.3 ms), not rebuild-on-change work. The probe's number includes the fake's Live poll period.
- **Batch time does not grow with the rows held**: Time at 200k lines 40.6–43.0 ms (Filter on / Filter + Highlight), 1M lines 42.7–44.6 ms; the rows worked are 1,000 in both. File order with the batches to the first file: 192 ms at 200k and 1M lines (ticket 11).
- **Stopped runs: none**, before or after. The "a run longer than the gap never commits" risk of 05 did not occur on this data, and now runs are tiny so it should not on a heavy Filter either (not measured with a text Filter).

### Still slow

- File order when a batch goes to a file that is not the last listed: about 190 ms, 4x Time. Every batch rebuilds the Space (54 ms of it from scratch at 1M, 37 ms at 200k), tests and paints all 1.0M rows, and about 140–155 ms are elsewhere, not found. Ticket `11-file-order-middle-insert-rebuilds-all-rows.md`. Ticket 01's "File appends" holds only for the last listed file.
- A new Filter takes 115–155 ms to commit while its run takes 2 ms (about 120 ms outside the run, not located), 427–441 ms in File order for one change, and a wide Filter (98% pass) spends 138 ms in the pass and reads 1M rows in the Level lane. Ticket `12-filter-change-latency-outside-the-run.md`.
- Not measured: the main thread drawing a batch or a Filter change; a text Filter (the pass reads text); a window drag (05 (c)).
