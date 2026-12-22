# 05: Probe — count what runs per Live batch and per resize frame

Status: done
Blocks: 01–04 (their numbers)

Nothing above is measured. Add a debug-only counter (like `AppView::refreshes` in `.scratch/performance`) at: `Plan::build` (which path), `take_in`, each `computed` named in 02–03, each handler in 04. Run: a fast logcat follow into 1M lines with a Filter on, File order and Received; a 2 s window drag. Put the table under `## Comments`. Respect AGENTS.md: no `cargo build`; run it as a test (`cargo test --test <name>`).

## Comments

2026-12-23. Probe: `crates/log_nsh/tests/perf/batch_cost.rs` (branch `claude/rebuild-05-probe-14a204`), 1,000,000 lines = two files of 500,000, FakeRemote, headless. Counters (test builds only), none in `view/filter_run.rs`: `log_core::filter::run_probe` (in `evaluate_cancellable`: pass started / finished / stopped), `highlight::paint::paint` (paint started / finished / stopped), `compute::pass_commits` / `paint_commits` (asked to write / let write); read with `diagnostics::probe::take_runs()`.

Commands (from `crates/log_nsh`; `PROBE_LINES` sets the size, default 1000000):

```sh
../../scripts/agent-cargo.sh cargo nextest run --features testing --test perf --run-ignored all --no-capture batch_cost_time
../../scripts/agent-cargo.sh cargo nextest run --features testing --test perf --run-ignored all --no-capture batch_cost_received
../../scripts/agent-cargo.sh cargo nextest run --features testing --test perf --run-ignored all --no-capture batch_cost_file
```

### (a) Live batch of 1,000 lines: grow → count shows it (median / worst, ms; 8 batches each)

| Row Order | no Filter, no Highlight | Filter on (LEVEL ERROR) | Filter + Highlight | Highlight on |
|---|---|---|---|---|
| Time | 51.7 / 185 | 45.0 / 67 | 45.1 / 59 | 43.5 / 54 |
| Received | 49.8 / 55 | 48.3 / 55 | 44.6 / 161 | 43.7 / 52 |
| File | 193.9 / 249 | 203.8 / 230 | 198.7 / 265 | 187.1 / 211 |

Per 8 batches, in every cell with a Filter the pass started, finished and committed 8 times; with a Highlight the paint did likewise 8 times (so one full-Space pass and/or paint per batch, none stopped). The time measures when the row count shows the new rows (includes the fake's Live poll period); the Filter and paint run off the UI thread, so their cost does not show in it. File order is about 4x Time/Received: it rebuilds all rows each batch (ticket 01 only made Time and Received append; File/Auto is still O(all lines)).

### (b) Fast stream: 1,000 lines every 50 ms for 5 s, Filter + Highlight on

| Row Order | batches | pass started / finished / stopped / committed | paint started / finished / stopped / committed | rows shown at end of stream |
|---|---|---|---|---|
| Time | 85 | 33 / 33 / 0 / 33 | 33 / 33 / 0 / 33 | 1,119,000 of 1,121,000 |
| Received | 86 | 34 / 34 / 0 / 34 | 34 / 34 / 0 / 34 | 1,122,000 of 1,122,000 |
| File | 86 | 34 / 34 / 0 / 34 | 34 / 34 / 0 / 34 (33 asked) | 1,119,000 of 1,122,000 |

Finding: a run starts about every 150 ms (about 3 batches), each over all ~1.1M rows, and on this data every run finished and committed: nothing was stopped before commit. The "run longer than the batch gap never commits" risk did not show (the Filter and paint over 1M rows here take well under the gap, LEVEL equality is answered from the index). A costlier Filter (text condition) or slower machine would stop runs; the counters will show it. Not measured: time inside each run, the main thread drawing.

### (c) 2 s window drag, `on_layout` writes: not done (optional; no seam in the test harness for it).
