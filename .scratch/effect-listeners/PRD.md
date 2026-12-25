# Effects and listeners: what still runs for nothing

Status: done (01 to 05, 2026-12-25; the figures below are from before, each ticket has those after)

**Checked again on 2026-12-25 at `b358137c`**, after OTLP records, the title bar, the tab strip and the Commands redesign came into main: 01–04 all still stand (line numbers brought up to date, 01 has a second reader), and 05 is new here. See "What came into main since".

Review of 2026-12-25 of every `effect` of `crates/log_nsh/src` (115 then, 119 now, the Widget Book left out), the memos and regions that read the signals set on each Live batch (`w.file`, `w.spaces`, `w.live.info`, `found`, `passing`, `paints`), and the timers. Read from code, then measured (below). It follows `rebuild-on-change/` and `signal-placement/`.

## What was found

The heavy effects (Filter pass, row paints, Focus lines, Search scan, columns) are in order: off the UI thread, by the batch, cancelled or coalesced. What is left is on the UI thread:

| # | What | When | Measured | Severity |
|---|---|---|---|---|
| 01 | A Search is announced as new on every batch; the open Inspector makes its whole body again | Live + a Search | 2 runs a batch where none is needed; 1.4 ms a batch at 300 rows, 10.5 ms at 2,000 | high for long blocks, low for one line |
| 05 | Each key typed in a command's Script writes its file and reads every commands file again | typing a Script | 5.5 to 6.5 ms a key | high for who types there |
| 02 | Effects write files on the UI thread with a full disk flush | layout, history, Bookmarks lists, `spaces.json` | 5.6 to 6.6 ms a write | medium |
| 04 | The ruler's Highlight lane counts every row when there is no Filter | Live + a pinned rule, no Filter | 3 runs a batch, 1 ms in all at 1M lines | low, grows with the lines |
| 03 | Seven listeners of `w.spaces` run for nothing | every Live batch | 0.055 ms a batch with 20 Log Spaces | none: closed but for one line |

Order: 01, 05, 02, 04. None blocks another. At 120 Hz a frame is 8.3 ms.

Measured on 2026-12-25 on this Mac, headless, in the dev build of the tests (the app's own code lightly optimized), so the times say how the pieces compare, not what a release build takes to the last digit. How to run it again: the heads of `crates/log_nsh/tests/perf/effect_cost.rs` and `tests/terminal_commands/script_key_cost.rs` (ignored tests; timers: `diagnostics::probe::timed`, nothing in the app).

## Looked at, no problem found

- `view/filter_run.rs` (3), `focus/tabs.rs` `list_lines` / `find_hits`, `view/grid/widths.rs`, `inspector/band.rs`, `shell/status_bar.rs` selection, `otel/traces` (the model reads on its own thread), `focus/patterns.rs` (at most four recounts a second), `marks/kept.rs` (behind a memo), `bottom/actions.rs`.
- Pairs that write each other (`view/tab_view.rs` `both_ways`, `view/actions.rs` Focus Tabs): an equal write notifies no one, so they stop.
- `bottom/mod.rs` measuring after a resize: a timer made in an effect goes when the effect runs again, so a burst measures once.
- `live/pump.rs` `take_in`: its writes are one `batch`.
- Timers: the pump's idle tick does nothing; `sync_cwd` and latency write only on a change.

## What came into main since

Read: the new or changed effects, memos and regions of `9cd51be7..b358137c`. No new one is heavy on a Live batch.

- `inspector/around.rs`: the line is read off the UI thread, after a pause, and dropped when the current line moves on. Only its read of `found()` is wrong (01).
- `inspector/band.rs` `below`: `next()` runs on the UI thread at each batch and each move of the current line. Mostly it looks at one row; it looks at up to 200,000 (`LOOK_BACK`) when the current line is followed by that many without a time of their own. The same limit holds for `Previous line`. Rare, so no ticket.
- `view/grid/gutter.rs` `line_said_above`: follows the list only for Record Rows of a Focus Tab, two look-ups a row in sight.
- `view/grid/frame.rs` `line_note`: a look each 100 ms, only while the note shows.
- `shell/tab_order.rs`, `tab_strip.rs`, `bottom_tabs.rs`, `tab_bar.rs`: run on tabs, not on batches; the order effect that writes what it reads stops at an equal order.
- `shell/title.rs`: the parts that ask the disk follow the Build, not the batch.
- `devices/title_item.rs`: works out the Transfers of all Devices at each change of `w.dev.rt`, always in the window now. Small for a few; it makes the rest of `signal-placement/06` (one signal for all Devices) a little more worth doing.

## Old tickets whose status is out of date

In `signal-placement/`, by the code now: 05 is done (`devices/tab.rs` `sign_in`), 06 points 1 and 3 are done (`sync_cwd`, progress at 10 a second), 07 point 1 is done (`batch` in `take_in`). They still say `ready-for-agent`. `w.dev.rt` is still one signal for all Devices (the rest of 06).

## Not checked

The app in a window, layout and drawing, a release build, and the Cloud PC (Windows, slow disk): tickets 02 and 05 may weigh more there.
