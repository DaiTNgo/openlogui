# 01: The Gutter is as wide as its line numbers need

**What to build:** a log of 5,000 lines gives the room its Gutter does not use to the columns, with nothing to switch on. A log with very large line numbers shows them whole.

Today the width is the constant `COL_GUTTER` (80 pt), read in `grid/gutter.rs`, `grid/header.rs` (the empty head and the resize handles' places), `grid/frame.rs` (the TIMESTAMP rule, `content_width`), `view/columns.rs` and `view/nav.rs` (the Time Gap label).

**Blocked by:** None (can start immediately). On 2026-12-24 the main checkout had uncommitted changes in `view/columns.rs`, `view/grid/header.rs` and `tests/views/column_resize.rs`: start once they are committed.

**Status:** done 2026-12-24, on branch claude/gutter-width, not merged

- [x] The width fits 4, 6, 8 or 10 digits: the smallest step that holds the largest number the Log Space can show. Steps of two digits, so a live or loading log seldom moves its columns
- [x] The largest number is the larger of the row count and, when the Scope dropped lines (`file_numbered`), the last line number of each file; it is read from what the index holds, never by walking the rows
- [x] The Main View and the Bottom View use the same width, so their columns still line up
- [x] While a Log Space is open its Gutter grows but does not shrink (as Auto columns do, `WidthMemo::seen`); another Log Space has its own width
- [x] A step reached by a Live batch or by indexing goes through `refresh_widths`, so it is one change on the next frame, together with the columns
- [x] The width follows the size the numbers are drawn at; no number is cut or runs over the border, at the smallest and largest Data Font Size
- [x] The number, the triangle, the `+`, the Bookmark bar and the notch do not cover each other at 4 digits
- [x] Every reader of `COL_GUTTER` uses the new value: header, resize handles and guide line, TIMESTAMP rule, sideways scroll width, Time Gap label
- [x] Headless tests: the step on each side of 9,999 / 10,000 lines; a Scope that keeps few lines of a long file; a Live Log Space crossing a step; both views lined up (`columns_line_up.rs`, `column_resize.rs`)

## Comments

2026-12-24. From the source, not measured in the running app. The room beside the number is 24 pt (16 left, 8 right, `grid/gutter.rs`), which leaves 56 pt for digits today.

2026-12-24. Done: `ColWidths::gutter` (`view/grid/widths.rs`) replaces `COL_GUTTER`; `Space::largest_number` in log_core. 4 digits: 57 pt, 6: 71, 8: 86, 10: 100, so a log of 1,000,000 lines or more has a wider Gutter than the 80 before, where 8 digits did not fit beside a triangle. The numbers are `text_xs`, so the Interface Text Size changes the width and the Data Font Size does not. Tests: `gutter_width.rs`, a unit test of the steps in `view/grid/mod.rs`, the scoped file in `log_core/src/space/tests.rs`. By arithmetic only, not by a test or in the running app: that the `+`, the triangle and the bar are clear of the number, and the width at other text sizes. `dock_conditions.rs` fails on main without this change too.
