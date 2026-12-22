# 01: A Live batch rebuilds every row outside Time / one-tick Received

Status: needs-triage

`Plan::build` (crates/log_nsh/src/live/held/space.rs ~141) adds to the last build only when `Space::appended[_in]` accepts. It builds from scratch (all rows, `Space::of_arrival_with` / `of_read_with`) when:
- Row Order is File or Auto (`adds` false, plan() ~1027) — even one new line in the last file;
- Received and `ticks > 1` (the UI thread was slower than the pump: more than one pump pending);
- `alone_formats_are` differs, or `rebuild` is set (Clock Offset change, order change);
- `appended_in` returns None (a file shrank, `File` order with new lines in two files).

Under fast input the second case feeds itself: a slow full build makes the next tick `ticks > 1`, which is full again.

**Do:** measure how often each path runs on a fast logcat (probe, ticket 05). Then: File order, append when only the last file with lines grew (the `appended_in` File branch already does that, but `build` skips it for File/Auto — check why); Received with `ticks > 1`, append the pumps in order instead of rebuilding from `arrived`.
**Done when:** a probe of N batches into a 1M-line space shows batch time not growing with total rows in every order the Live picker offers.
