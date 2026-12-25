# 01: Follow goes off by itself each time the Live Window drops its oldest lines

Status: done on branch `claude/flood-interactions` (2026-12-25), not merged

**Blocked by:** none. Same place as 02: do them together.

## What happens

Following, nobody touching anything: at a trim the view stops at the line it was on, the status bar goes from "Following" to "Follow ↓ N new", and new lines are no longer shown until the user presses it. Not seen in the real app yet; found headless.

## Measured (`flood_follow_stays`, 40 s, two files)

| Lines/s | Live Window | Trims | Follow went off |
|---|---|---|---|
| 200 | 5,000 | 8 | 8 |
| 1,000 | 10,000 | 19 | 20 (one was off at the start) |
| 1,000 | 30,000 | 6 | 6 |
| 2,000 | 30,000 | 13 | 13 |
| 5,000 | 30,000 | 31 | 0 |
| 5,000 | 100,000 | 10 | 0 |

## Why (read in the code, not proven by a fix)

nsh-core 0.11 keeps the rows in view in place by their key when rows above them go. After that its `ListState::anchor_end` (`core/list.rs`) compares with the end from before the trim: the content got shorter (`end <= was`), so it does not go to the new end. The batch's new rows are then below the view, `viewed` (`live/install.rs`) sees that the last row does not show, and sets `at_end` to false. At 5,000/s nsh does not find the rows (02), the offset is clamped to the end, and Follow survives by accident.

`keep_place` (`live/pump.rs`) does nothing for the view while following.

## Do

After a build with a new lineage, when `at_end` was true before it, scroll to the end and keep `at_end`. Not while the user is scrolling.

## Done when

`flood_follow_stays` says 0 at every rate above, and a normal test (small Live Window, one trim, following) fails without the change. Test one file alone too.

## Done

The list takes a trim in two steps (`hold_list` in `live/pump.rs`): first as many rows as stayed, one frame (16 ms) later the new ones. Then the end of the list is the end again, and Follow goes on.

Measured after: `flood_follow_stays`, 40 s: Follow off 0 times at every rate (200/s w5,000: 8 trims; 1,000/s w10,000: 19; 1,000/s w30,000: 6; 2,000/s w30,000: 13; 5,000/s w30,000: 63). Test: `live_trim::follow_stays_on_over_trims` (fails on the code before).
