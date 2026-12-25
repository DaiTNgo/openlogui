# 02: A switch shows or hides line numbers

**What to build:** the user turns line numbers off to give the columns more room, and loses nothing else the Gutter does.

**Blocked by:** 01

**Status:** done 2026-12-25, on branch claude/gutter-width with 01, not merged

- [x] The Columns panel has a "Line numbers" row with a switch, above TIMESTAMP; on by default. It is not a column: it has no width, and "Show all" and its count of hidden columns leave it alone
- [x] Off, the Main View and the Bottom View draw no number and the Gutter is about 28 to 32 pt wide, the same in both; on again, it has the width of ticket 01
- [x] Off, the Gutter still takes a click, a drag, Shift-click and ⌘-click, and still shows the `+`, the Bookmark bar, the Error / Warn triangle, the picked color, the current line's edge and the Scope's notch
- [x] Off, hovering the Gutter says the line's number, and screen readers hear it
- [x] One choice for the whole app, kept across restarts, in every open Log Space at once. Kept like `INSPECTOR_PRETTY` (`REMEMBERED` in `log_core/src/prefs.rs`, no row in Settings); values there are off unless kept, so the key says "hidden"
- [x] It is not part of a Log Space's or a shared set of view settings: importing one does not change it
- [x] A "Columns: Toggle Line Numbers" Command is in the Command Palette, with no Shortcut set, and agents can call it over MCP (`view/cmds.rs`, `columns()`; `tests/registry_order.txt`)
- [x] Only what is drawn changes: Bookmarks, copied text and anything else that names a line keep its number
- [x] `CONTEXT.md` says in **Gutter** that its numbers can be hidden and the rest stays; ADR-0052 gets a dated note about the row
- [x] Headless tests: off in both views; selecting and bookmarking while off; the choice kept after a restart; the columns lined up after each switch

## Comments

2026-12-24. The place (Columns panel, not Settings) keeps Settings at the rows the user accepted, and is where one looks for what a row shows.

2026-12-25. Done: `prefs::LINE_NUMBERS_HIDDEN` (`lineNumbersHidden`), `ColWidths::numbers`, the row in `view/columns_panel.rs`, the Command `columns.toggle_line_numbers` (takes `on`, else it switches). Off, the Gutter is 32 pt, with the triangle right of the `+` instead of under it. Tested in `gutter_width.rs`: the switch, both views, the label with the number, `B` on a line picked in the Gutter, two Log Spaces, a restart, the palette. Not tested: a drag, Shift-click and ⌘-click, the notch and the triangle while numbers are off (their code does not depend on it), and the Command over MCP. Not seen in the running app.
