# 03: A press on "Follow ↓ N new" is lost when a batch lands during it

Status: done on branch `claude/flood-interactions` (2026-12-25), not merged

**Blocked by:** none

## What happens

The button is made again on every batch, because its label counts the new lines. A press that is down when that happens ends on a button that is gone, and nothing happens. It does not take a flood: 20 lines a second are enough. Keyboard focus on the button would go the same way (not tested).

## Measured (`flood_follow_button`, 12 presses each)

| Asked to hold | No stream | 20 lines/s | 1,000 lines/s |
|---|---|---|---|
| 16 ms | 12 | 8 | 7 |
| 50 ms | 12 | 5 | 6 |
| 80 ms | 12 | 4 | 3 |

The harness adds time of its own: the button was really down for about 90 to 180 ms (median). A quick click loses less often than this.

`flood_panels`: `live-follow` made again 27 times in 4 s; no other named element outside the rows was.

## Why

`follow_chip` (`live/ui.rs`): one `dynamic` reads `unseen` and builds the button from it.

## Do

Keep the button; bind only its text (and, compact, its name) to `unseen`. Only paused, following or not, and compact should build it again.

## Done when

`flood_follow_button` is 12 of 12 at every rate, and a normal test checks that the button's node stays the same over a batch.

## Done

The button stays; only its words are bound to the count (`follow_chip` in `live/ui.rs`).

Measured after: `flood_follow_button`: 36 of 36 at 20/s and 36 of 36 at 1,000/s (were 17 and 16). Test: `live_trim::the_follow_button_is_the_same_one_over_batches` (fails on the code before).
