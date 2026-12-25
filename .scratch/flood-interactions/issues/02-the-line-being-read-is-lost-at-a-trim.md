# 02: Above about 1,700 lines a second the line being read is lost at each trim

Status: done on branch `claude/flood-interactions` (2026-12-25), not merged

**Blocked by:** none. Same place as 01.

## What happens

Scrolled up, at a trim that comes with more than about 256 new rows, the view stays at the same row number and so shows other lines, thousands further on. Near the end it lands at the end, and Follow comes back on. What depends on the rows in view goes with them:

- a gutter drag being held goes on from its first line to whatever is now under the pointer: 3,387 to 15,673 lines selected instead of 6;
- a line's menu closes before anything is chosen (4 of 5 with a 30,000 window, 1 of 5 with 100,000).

## Measured (`flood_reading`, 9 s each)

| Lines/s | Live Window | Top line lost |
|---|---|---|
| 1,000 | 30,000 | 0 |
| 2,000 | 30,000 | 1 of 7 trims, scrolled up 3,000 rows |
| 5,000 | 30,000 | each trim, by 3,001 to 6,803 lines |
| 5,000 | 100,000 | each trim, by 8,309 to 20,321 lines; Follow came back by itself in 3 of 4 |

## Why

In a list of more than 4,096 rows, nsh-core looks for a live row's new place only within 256 rows (`INDEXED_WINDOW_PAD`, `core/components.rs`, `diff_indexed_live`) of its old index, or of that index moved by the change in count. A trim that drops R rows and adds A leaves the row A away from there. A > 256 in one 150 ms tick finds nothing. This was a known risk of `live-keep-place` (`openspec/changes/archive/2026-12-18-live-keep-place/design.md`, Risks), with the fallback written down there and not needed then.

## Do

The fallback: `keep_place` already works out the new row of every row in view (`to(r)`). When the list did not hold the top one, scroll to its new row with the same offset within it. Then check the held drag and the open menu: the cells of the rows in view may still be made again, which is what closes the menu. If so, do not take a trim while a drag or a menu is open.

Raising the limit in nsh would fix it for every list; ask upstream as well.

## Done when

`flood_reading`, `flood_drag` and `flood_hands` at 5,000/s are right with windows of 30,000 and 100,000, except where a line in view really left the Live Window.

## Done

The same two steps: the list finds each line again, so its cells, a drag and a menu stay. `Space::rows_trimmed` says which rows left.

Measured after: `flood_reading` at 2,000/s w30,000, 5,000/s w30,000 and w100,000: the top line changed 0 times, Follow never came back by itself. At 5,000/s w30,000 a line's menu held 5 of 5; the gutter drag was right in 14 of 16, and the other two did not start (the script pressed a row number the trim had just changed). Test: `live_trim::the_line_read_and_a_gutter_drag_stay_over_a_trim` (fails on the code before). `a_lines_menu_stays_open_over_a_trim` passes on the code before too: it guards, it does not show the bug.
