# Search on Live: what is still slow

A read-only review (2026-12-20) of how Search follows a Live Log Space, after `performance/03` (incremental Live append) and the `pending` fix that lets a running scan end before the rows added meanwhile are appended (`search.rs`, `inflight` + `again`). Read from code only; nothing was measured, so each ticket starts with a probe.

What is already fine: a Live batch scans only its new rows on a single-file Space; the scan allocates nothing per line, runs in parallel off the UI thread, and a burst of batches now coalesces into one append instead of restarting from row 0.

What is left:

- A merged (multi-file) Space scans every file from line 0 when a batch is 4096 rows or more.
- Each append copies and re-optimizes the whole Matches set, so a batch costs time in the number of matches, not in the batch.
- The new coalescing path has no test.

Tickets are in `issues/`.

## Measured: a batch while a scan runs (2026-12-20)

`crates/log_nsh/tests/search_append_cost.rs`, `live_batches_while_a_scan_runs`: real scans (`Space::scan_rows`, one file, a regex Search), real time, arrivals and the two policies modelled (before: the batch stops the scan and scans from row 0; after: the scan ends, then only the rows that came meanwhile). Release, M-series Mac. The batches come faster than the app's 10 a second so that they overlap a scan on a small local file; on a big or Remote File a scan that long happens at the app's own rate.

| batches | policy | scans | lines scanned | Matches current | caught up after the last batch |
|---|---|---|---|---|---|
| 60 × 40,000 lines, every 3 ms | before | 59 full + 1 append | 108,600,000 | 0% | 108 ms |
| | after | 58 append | 2,400,000 | 47% | 2 ms |
| 100 × 20,000, every 1 ms | before | 99 full + 1 append | 200,000,000 | 0% | 98 ms |
| | after | 44 append | 2,000,000 | 18% | 1 ms |
| 300 × 5,000, every 1 ms | before | 299 full + 1 append | 674,250,000 | 0% | 123 ms |
| | after | 281 append | 1,500,000 | 47% | 1 ms |

At the app's default pace (30 × 20,000 every 100 ms) a scan ends before the next batch, so both policies are the same (30 appends, Matches current 89% of the time): the fix changes nothing there. Not measured: the app itself (signals, the commit on the UI thread); the policies are a model of `start` in `search.rs`.
