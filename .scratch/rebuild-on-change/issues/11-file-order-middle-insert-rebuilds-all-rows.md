# 11: File order rebuilds every row when a batch goes to any file but the last listed

Status: done (the ~140–155 ms is explained: it is the wait for the next `live::TICK`, a phase artifact of the probe; the build cost is real; option chosen: see Comments)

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

## Comments

2026-12-23, branch `claude/rebuild-11-fileorder-1f3afa`. Probe: `crates/log_nsh/tests/perf/file_order_latency.rs` (`file_order_hops_file`, `file_order_hops_time`), with test-only hop stamps (`diagnostics::probe::hop`, `testing` builds only, a no-op otherwise) in `live/pump.rs`: tick, worker locked, `pump`, `plan`, `Plan::build`, `take_in` (anchor, `commit`, `follow_bookmarks`, `put_loaded`, `w.file.set`, `keep_place`). 1M lines, two files of 500,000, 1,000-line batches to app.log, no Filter.

```sh
PROBE_GAP=400|jitter PROBE_BATCHES=16 ../../scripts/agent-cargo.sh cargo nextest run --features testing --test perf --run-ignored all --no-capture file_order_hops_file   # or _time; PROBE_GROW=worker
```

### Where the ~140–155 ms goes: the wait for the tick, not work

One File-order batch, ms after the grow (typical; 8 batches looked alike):

| hop | ms after grow |
|---|---|
| `tick: worker starts` | 80–129 |
| `pump` done (takes the lines) | tick + 6–11 |
| `plan` made | +0 |
| `Plan::build` done (from scratch) | +54–70 (about 55) |
| `take_in` (anchor, commit, follow_bookmarks, put_loaded, file set, keep_place) | +0–1 each, 0 ms between hops; `take_in` returned 3–9 ms after the build |
| count shown | 159–221 |

- Every hop on the UI thread (`take_in`: `anchor_bookmarks`, `commit`, `follow_bookmarks`, `put_loaded`, `set_file`, `keep_place`) is under 1 ms apart in the stamps; the only UI cost is the 3–9 ms until `take_in` returns (the batch's effects). The `BUSY` guard never skipped a tick, and the rebuilt Space is shown by the SAME tick that took the lines: no second tick is needed. `ticks > 1` does not apply (that is Received).
- The hidden 140–155 ms is the **wait from the grow to the next 150 ms tick (80–129 ms here)**, plus pump 6–11 ms and the status bar catching up. It does not grow with N because it is the tick period.
- **Why Time looked like 43 ms:** the probe grows, waits for the count, then settles 400 ms, so one batch cycle is about 600 ms = 4 ticks and the grow stays at the same phase against the tick every time. In Time order that phase happened to be "the tick comes about 25 ms later" (a lucky lock), in File order the build (55 ms) pushed the same cycle to "just after a tick" (80–129 ms wait). With a random phase (gap 400 + 0..150 ms jitter) Time is 81–92 ms, not 43.

Medians of 16 batches, 3 runs each (ms; noise: the machine ran other sessions' cargo builds; the jitter rows vary a lot between runs):

| Row Order | fixed gap 400 | gap 400 + jitter (random phase) |
|---|---|---|
| File (batches to app.log) | 196 / 195 / 190 | 132 / 150 / 195 |
| Time | 40 / 41 / 43 | 84 / 92 / 81 |

So the real difference between File (first file) and Time is about the 55 ms of the from-scratch build plus the 3–9 ms of take_in, plus noise: roughly +50 to +100 ms at random phase, not +150. The 150 ms tick is the floor of any Live batch (average wait 75 ms); ticket 10's "43 ms" for Time/Received was the lucky phase and not a typical number. (Ticket 12's 115–150 ms "outside the run" for a Filter change is probably the same kind of artifact: those probe lines also start a clock at a press and poll with fixed settles; check it for tick/phase alignment before looking for work.)

### No bug, no one-line slip

Nothing is lost or repeated between the pump and the screen, so nothing was fixed in the app (the only code added is test-only timers). The 140–155 ms is the tick period.

### Option 2 (cheaper from-scratch build)

Not changed. Reading `Plan::build` / `Space::of_arrival_with` (`log_core/src/space/open.rs`): the `rows` vector is a flat_map of `pack(f, l)` (a few ms for 1M u64s, not the main cost); the rest is `space_index` over all rows, `assembled` -> `count` (stats, levels, skew) over all rows and `widest_from`, each one pass over 1M rows, about 54 ms in total (37 ms at 200k). There is no single obvious win; a profile of those three passes would be needed, and they could at best make 55 ms into maybe 20–30 ms by running the passes in parallel. That is the only part option 2 can remove; the tick wait stays.

### Recommendation: option 1 (leave it), with the help text

A File-order batch to a file that is not the last listed costs the tick wait (same as every order) plus about 55 ms at 1M lines (about 37 ms at 200k) and the 1.0M-row Filter/paint runs of 3 ms each; the batch shows in one tick, not two. That is well inside the 150 ms tick and does not grow past what the user can see. Option 3 (rows per file) is a large change for 55 ms; not worth it. Say in the Live picker / Row Order help that File order is cheapest when the newest file is listed last (not done here: copy is the user's). If the stream rate ever exceeds one rebuild per tick (1,000 lines every 50 ms still ran: 87 batches, 34 runs, none stopped, ticket 10), option 2 is the next step.

Not measured: the main thread drawing the new rows after `take_in` returns (3–9 ms until the count is on screen is what the probe sees); a text Filter.
