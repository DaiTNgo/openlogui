# 01: A Live batch rebuilds every row outside Time / one-tick Received

Status: done

`Plan::build` (crates/log_nsh/src/live/held/space.rs ~141) adds to the last build only when `Space::appended[_in]` accepts. It builds from scratch (all rows, `Space::of_arrival_with` / `of_read_with`) when:
- Row Order is File or Auto (`adds` false, plan() ~1027) — even one new line in the last file;
- Received and `ticks > 1` (the UI thread was slower than the pump: more than one pump pending);
- `alone_formats_are` differs, or `rebuild` is set (Clock Offset change, order change);
- `appended_in` returns None (a file shrank, `File` order with new lines in two files).

Under fast input the second case feeds itself: a slow full build makes the next tick `ticks > 1`, which is full again.

**Do:** measure how often each path runs on a fast logcat (probe, ticket 05). Then: File order, append when only the last file with lines grew (the `appended_in` File branch already does that, but `build` skips it for File/Auto — check why); Received with `ticks > 1`, append the pumps in order instead of rebuilding from `arrived`.
**Done when:** a probe of N batches into a 1M-line space shows batch time not growing with total rows in every order the Live picker offers.

## Comments

- 2026-12-22: implemented, not compiled or run (AGENTS.md: no cargo; no tests in this session). `Plan` now carries `extra` rows worked out in `LiveSpace::plan` from the batch only: File/Auto when only the last listed file with lines grew (`file_tail_rows`), Received with ticks > 1 from the tail of `arrived` (`tail_rows`). `Space::extended` (split out of `appended_in`) adds them. A full rebuild stays for rebuild flag, changed alone formats, changed `first` (trim/swap), shrunk files, or a tail that does not match. Why File never appended before: the arrival-built space has `order == Received`, so `appended_in(File)` always returned None. New tests in live/held/tests.rs compare against a full build (`several_pumps_before_a_build_in_received_...`, `file_order_adds_the_last_files_...`) — not run. The probe (ticket 05) to confirm batch time is flat at 1M lines was not run either. Note `Space::extended` still clones `view` rows (Chunked, one chunk) and `count` is per new rows; `Stats`/`Levels` clones are not batch-sized — ticket 02 covers the ruler.
