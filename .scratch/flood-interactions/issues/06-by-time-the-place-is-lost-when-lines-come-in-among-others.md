# 06: By time, the line read is lost when lines come in among those shown

Status: done, in local main (2026-12-25)

## What happened

Row Order Time, two files, one behind the other: its new lines come in among older ones. 01, 02 and 04 followed only new lines at the end, so all three problems were still there. Received, the order a Live Log Space starts with, was not affected.

## Measured (window 30,000 a file; the second file behind by `FLOOD_LAG` lines)

| Probe | Before | After |
|---|---|---|
| `flood_follow_stays` 1,000/s, 2,000 behind | Follow off at 12 of 12 trims | 0 of 12 |
| `flood_reading` 5,000/s, 10,000 behind | the top line changed at every trim and between them, 800 to 6,000 lines each; Follow came back by itself | 0 changes in 57 trims |
| `flood_focus_reading` 1,000/s, 2,000 behind | the top line changed 41 times in 20 s, empty in 3 looks | 0, 0 |

UI thread at 5,000/s, window 100,000, after: following p99 6.2 ms, worst 10.6 (Received: 6.0, 9.2); scrolled up p99 6.0, worst 9.6 (Received: 0.2, 5.3). By time was not timed before the fix.

## Done

- `Space::rows_moved` (was `rows_trimmed`): where each row of the older build is now, past lines that left and lines that came in. It counts the older build's lines from its rows: builds share the file, which has grown since.
- `hold_list` (`live/pump.rs`): the first step gives the list as many more or fewer rows as the line held moved.
- `kit/read_at.rs`: an nsh list finds its place by a line that still has a neighbor beside it. Two files in turn leave none, so the place read is measured at each scroll, and the list is put back there in the same commit. Main View and Focus.

Tests: `live_trim::by_time_*` (4), `by_time_each_row_is_followed_past_lines_that_left_and_lines_that_came_in_among_them` (log_core).

Not covered: with Find Filter on, the Focus may show the hits of the build before for a moment (read in the code, not seen). The real window, a release build and the Cloud PC are not measured.
