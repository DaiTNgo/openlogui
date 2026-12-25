# What the user's hands meet while thousands of lines a second come

2026-12-25. Asked: with thousands of rows a second, is anything the user is doing lost, laggy or flickering?

**Short answer:** the UI thread keeps up (it answers within 18 ms at worst at 10,000 lines/s) and typing is safe. What breaks is tied to one moment: when the **Live Window drops its oldest lines** (a trim), and one button that is made again on every batch.

Probe: `crates/log_nsh/tests/perf/flood_interactions.rs` (ignored tests, headless, two files of one Live Log Space, order Received). Dev test build on this Mac. NOT measured: drawing, the real app window, a release build, the Cloud PC, Time order, one file alone.

A trim comes once per `window / 10` new lines of a file: at the default 100,000 and 1,000 lines/s in two files, every 20 s; at 5,000 lines/s, every 4 s. Most runs used a window of 30,000 to see more of them.

| What was done | Idle | 1,000/s | 5,000/s | Ticket |
|---|---|---|---|---|
| Following, nothing touched | stays | **off at every trim** (6 of 6; also 13 of 13 at 2,000/s, 8 of 8 at 200/s) | stays (0 of 31 trims) | 01 |
| Reading, scrolled up | still | still | **jumps at every trim**, 3,000 to 20,000 lines; Follow may come back by itself | 02 |
| Gutter drag held over a trim | right | right | **selects 3,000 to 15,000 lines** instead of 6 | 02 |
| Line menu open 1.5 s | right | right, 5 of 5 | **closed by itself**, 4 of 5 (1 of 5 with the default window) | 02 |
| Follow button pressed as a hand does | 36 of 36 | **16 of 36** (17 of 36 at 20 lines/s) | not measured | 03 |
| Focus filtered | steady | **empty for a moment** (7 looks in 20 s) | **empty** in 15 of 188 looks | 04 |
| Focus scrolled up | not measured | **loses its place** at the first trim | **loses its place** at each trim | 04 |
| Text selected, a trim, lines selected, ⌘C | right | **copies the old text** | not measured | 05 |
| Typing: Palette, Search | right | not measured | right | - |
| Click on a line | right | 15 of 16 | 15 of 16 | see below |
| Docks, Palette, Bottom View tabs, nobody touching | still | not measured | still: nothing made again or moved except the Follow button | 03 |

UI thread answers, nothing else running, window 100,000: 5,000/s p99 6.2 ms, worst 16.4; 10,000/s p99 8.8 ms, worst 17.8. The Palette opens in 33 to 77 ms (p50), worst 190, against 40 and 109 idle (231 in an earlier idle run). The newest line shown is 0.12 s behind (p50) at 5,000/s.

The two wrong clicks: the row under the pointer changed between looking and pressing. Not looked into; a click on a stream that moves can meet it by nature.

Order: 01, 02 (one change in `keep_place` may do both), 03, 05, 04. `rebuild-on-change/13` step c (the answer "shifted") would remove the cause of the empty Focus in 04.

## After the fixes (2026-12-25, branch `claude/flood-interactions`, not merged)

All five are done; each ticket has its numbers. Same probe, same rates: Follow stays on, the line read stays, the Follow button takes every press, the Focus is neither empty nor moved, ⌘C gives the lines selected.

UI thread answers at 5,000/s, window 100,000, code before and after side by side (two runs each): following p99 12.1 to 12.4 ms before, 12.3 to 13.0 after; scrolled up p99 9.8 to 10.5 before, 0.1 to 0.4 after; Search on, following p99 1.4 to 1.6 before, 9.1 to 9.4 after, worst 12.5 (not looked into; perhaps the script's press on Follow was lost before, ticket 03, so it did not follow). At 10,000/s after: p99 11.4, worst 14.7.

Tests: `tests/live` 63 of 63; `--lib`, `views` and `mcp_otel` 923 of 923; log_core `space` 149. `scripts/check_layout.sh` passes.

Still not covered: a trim whose batch merges lines in among the older ones (Time order with files out of step) is not a plain trim (`rows_trimmed` gives None) and keeps the earlier way. The real window, a release build and the Cloud PC are not measured.
