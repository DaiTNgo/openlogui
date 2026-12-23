# 06: Left dock names, the Time Gap label, and a guard test

**Type:** AFK, except the Time Gap (HITL). **Status:** needs-triage. **Blocked by:** None; the guard's list shrinks as 01-05 land.

1. **Log Space name over "Arrival time"**: `shell/left_dock.rs` `row_of` gives the name `max_w(150).truncate()` with no shrink, and the `arrival-*` label is `flex_none`. A long name overlaps it by 59 at every width. The name must shrink; "Arrival time" becomes an icon with a tooltip when the row is narrow. The Device name in the file row is crushed to 31 (`pixel-7`): give it the room first.
2. **Time Gap label** (`view/nav.rs` `gap_mark`): an opaque label at `left_4` covers up to 51 of the line number and 6 of TIMESTAMP, at every width. The comment says running into TIMESTAMP is accepted; covering the line number is not mentioned. Seen from the geometry only, not on a screenshot. **Owner decides:** keep it, or put it in the gutter's free part.
3. **Guard**: a GUI test that walks `Screen::layout_nodes()` on the main screens at 720, 960 and 1280 and fails on a text that overlaps another in the same layer or is cut without "…". Known cases go in an allowlist that may only get shorter. Overlays (dialogs, menus, sheets) are a layer of their own.

- [ ] 1 fixed and tested with a name of 60 characters
- [ ] 2 decided
- [ ] 3 in the suite, with the allowlist
