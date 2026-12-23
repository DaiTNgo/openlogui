# Responsive and hints (2026-12-23)

Review of `log_nsh`: text drawn over text or cut without "…" when the window is narrow, and hints that nobody needs. Research only; no product code was changed.

## How it was measured
- A temporary probe over the GUI tests read every text's laid-out box at 720, 960 and 1280 pt wide (720 is `WINDOW_MIN_W`), at commit 187ef464. It reports overlaps, hard cuts, overflow and crushed text. The 1280 run was stopped at 209 of 272 tests, so a problem only at 1280 may be missing.
- The real app was photographed at 720 and 960 (`shots/`).
- Numbers are in pt. Dialogs, popovers and sheets over the grid were left out: they are meant to cover it.

## Tickets
| # | Ticket | Worst at | Type |
|---|---|---|---|
| 01 | Docks leave no room for the log | 720 | HITL |
| 02 | Settings and Keymap rows | 720-960 | AFK |
| 03 | View bar has no order of giving way | up to 1280 | AFK |
| 04 | Long names in the picker, dialogs and forms | every width | AFK |
| 05 | Bottom View columns | every width | AFK |
| 06 | Left dock names, Time Gap label, a guard test | every width | HITL (Time Gap only) |
| 07 | Hints: one rule, docks, Terminal, Bookmarks | - | AFK |
| 08 | Hints: Settings help lines | - | HITL |
| 09 | Hints: forms and dialogs | - | AFK, after 07 |

Order: 02 (worst to look at) → 01 → 03 → 07 → 04, 05, 06 → 08, 09. 02 and 08 change the same rows: do not run them at once.

## Rules used
- A name shrinks and ends in "…" with its full text in a tooltip; a control never shrinks below its label. `ui()`/`mono()`/`cap()` do not cut by themselves: they need `.flex_shrink(1.0).min_w(px(0.0)).truncate()`.
- MESSAGE is never cut to save work. Nothing moves on hover.
- Bars give way by tier from their own width (ADR-0050).

## Not verified
Dark theme, Windows, a large Data Font, and the wording of the new hints. The status bars were done in `status-bar-responsive` and are not repeated here.
