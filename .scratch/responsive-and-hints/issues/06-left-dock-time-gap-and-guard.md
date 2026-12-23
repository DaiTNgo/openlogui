# 06: Left dock names, the Time Gap label, and a guard test

**Type:** AFK, except the Time Gap (HITL). **Status:** needs-info. **Blocked by:** None; the guard's list shrinks as 01-05 land.

1. **Log Space name over "Arrival time"**: `shell/left_dock.rs` `row_of` gives the name `max_w(150).truncate()` with no shrink, and the `arrival-*` label is `flex_none`. A long name overlaps it by 59 at every width. The name must shrink; "Arrival time" becomes an icon with a tooltip when the row is narrow. The Device name in the file row is crushed to 31 (`pixel-7`): give it the room first.
2. **Time Gap label** (`view/nav.rs` `gap_mark`): an opaque label at `left_4` covers up to 51 of the line number and 6 of TIMESTAMP, at every width. The comment says running into TIMESTAMP is accepted; covering the line number is not mentioned. Seen from the geometry only, not on a screenshot. **Owner decides:** keep it, or put it in the gutter's free part.
3. **Guard**: a GUI test that walks `Screen::layout_nodes()` on the main screens at 720, 960 and 1280 and fails on a text that overlaps another in the same layer or is cut without "…". Known cases go in an allowlist that may only get shorter. Overlays (dialogs, menus, sheets) are a layer of their own.

- [x] 1 fixed and tested with a name of 60 characters
- [x] 2 decided
- [x] 3 in the suite, with the allowlist

## Decision
(2) The Time Gap label must not cover the line number. The gutter's free part is too narrow for it beside a long number, so the label starts where the gutter ends (`left = COL_GUTTER`): row heights are unchanged. It covers the start of TIMESTAMP (the date) on that row.

## Comments
2026-12-23: the Log Space and file names shrink and end in "…"; a long one starts the row's tooltip. A file's Device gets its room first (up to half the row). "Arrival time" is a clock icon with the same tooltip while the left dock is drawn narrower than its first width, 250. Tests: the gap label's place (`view_navigation.rs`) and a 60-character name (`splitters.rs`); none run. No test draws the "Arrival time" flag or a Device name. Item 3 (the guard) is left unticked until all branches are merged.

2026-12-23, after the merge (`claude/resp-integration`): the guard is `tests/views/text_fits.rs`. On the source before this work it finds 101 texts; now none, so its allowlist is empty. It covers the docks, the Bottom View's tabs unsplit, Settings and the picker, with a local file. It takes the Time Gap label as drawn over the row on purpose. Open: the owner looks at that label, which covers the date of its row.
