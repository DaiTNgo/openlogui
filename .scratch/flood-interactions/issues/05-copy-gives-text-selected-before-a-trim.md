# 05: After a trim, ⌘C can copy text selected earlier instead of the lines selected now

Status: done on branch `claude/flood-interactions` (2026-12-25), not merged

**Blocked by:** none

## What happens

Select text in a cell; a trim comes; select lines in the gutter; ⌘C. The clipboard gets the old text, and nothing says so. The Line Menu's "Copy line" is not touched by this.

## Measured

- `flood_drag` with "text then a menu", 1,000/s: 3 of 3 copied the old text; idle 0 of 3.
- `flood_stale_text`, 1,000/s: 1 of 6; idle 0 of 6.

## Why (read in the code; it fits the runs, not proven by a fix)

`text_selected` (`marks/markers.rs`) remembers the selection as `"{row}:{cell}"` and clears `sel_text` only when the cell that says "nothing selected" has that same row number. A trim gives the rows new numbers, so the cell reports with another one and `sel_text` stays. `copy` (`marks/selection.rs`) takes `sel_text` before the selected lines. `keep_place` moves `text_sel` to its new row, but not the row in `sel_text`.

Any build that renumbers rows can do it, so also lines merged in above in Time order.

## Do

Renumber `sel_text` in `keep_place` with `text_sel` (or name the row by its `row_key`), and clear it when its line left. Selecting lines in the gutter should end a text selection by itself.

## Done when

A normal test: text selected, one trim, lines selected, ⌘C gives the lines. `flood_drag` ("text then a menu") is right at 1,000/s.

## Done

The text selected moves with its line, and goes when the line leaves; selecting lines in the gutter ends the text selection (`pick_lines`).

Measured after: `flood_drag` "text then a menu" 1,000/s: 3 of 3 right (were 0 of 3); `flood_stale_text`: 6 of 6 right. Test: `live_trim::copy_gives_the_lines_selected_after_a_trim_not_text_selected_before_it` (fails on the code before).
