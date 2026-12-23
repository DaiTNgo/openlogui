# 14: In Row Order Time, one line older than the last row rebuilds every row

Status: needs-triage

Found by reading the code (2026-12-23). Ticket 10 measured Time as cheap because its probe grew one file only; the other stood still.

**Measured** (2026-12-23, `../rate_cost_probe.rs`: two files, 100k rows, 1,000 lines/s in all, one file 300 ms behind; test profile, no screen; two runs, the second for Received and Time only). CPU is ms per second of the whole process:

| Row Order | CPU | CPU, Filter INFO | builds from scratch/s | ms each | rows the Filter tests/s |
|---|---|---|---|---|---|
| Received | 90-97 | 100-105 | 0 | - (append 0.6) | about 990 |
| Time | 335-400 | 921-952 | 6.2 / 4.5-5.2 | 35-46 | 449,000-529,000 |
| File (ticket 11) | 365 | 1,062 | 6.2 / 4.0 | 35-37 | 396,000 |

With the files only 5 ms apart Time still made 0.7-1.2 builds a second from scratch. The cost follows the rows held, so a larger Live Window is worse.

**Why:** `Space::appended_in` (`log_core/src/space/append.rs`) returns None for the whole batch when its earliest line sorts before the last row there is. `Plan::build` then takes `Space::of_read_with`: all rows from scratch and a new lineage, with everything ticket 13 lists after it.

**When:** two or more sources that write at the same time. Each batch holds the last 150 ms of every source, and sources reach the app with different delays, so nearly every batch has a line older than the last row. It is then a full rebuild per tick. Row Order Received, the default for Live, does not have this.

A line with no time and no Parent Line in a merged Log Space (`HAS_TIME == 0 && parent_dist == 0`) does the same.

**Search on top:** a changed lineage stops the scan under way, waits 100 ms and scans from row 0. When builds follow each other faster than pause + scan, the Matches would never be written. This is from reading only: at 100k rows the probe always got its Matches. (`inflight` only protects a scan of the same lineage.) The same holds for ticket 11's File order.

**Do:** rows older than the first new line do not move. Take the rows from that place on off the end, merge them with the new ones, and append: the cost is the overlap, usually a few hundred rows. The lineage needs "the same up to row N" so 06's memory answers `Grown { from: N }` with N below the old end; what is kept by row past N (passing rows, paints, levels, Matches, row cache, selection) is cut at N first.

**Done when:** a probe with two files growing together, one 300 ms behind, adds in Time as it does in Received; the rows equal a build from scratch.
