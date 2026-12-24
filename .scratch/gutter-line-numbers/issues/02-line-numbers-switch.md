# 02: A switch shows or hides line numbers

**What to build:** the user turns line numbers off to give the columns more room, and loses nothing else the Gutter does.

**Blocked by:** 01

**Status:** ready-for-agent

- [ ] The Columns panel has a "Line numbers" row with a switch, above TIMESTAMP; on by default. It is not a column: it has no width, and "Show all" and its count of hidden columns leave it alone
- [ ] Off, the Main View and the Bottom View draw no number and the Gutter is about 28 to 32 pt wide, the same in both; on again, it has the width of ticket 01
- [ ] Off, the Gutter still takes a click, a drag, Shift-click and ⌘-click, and still shows the `+`, the Bookmark bar, the Error / Warn triangle, the picked color, the current line's edge and the Scope's notch
- [ ] Off, hovering the Gutter says the line's number, and screen readers hear it
- [ ] One choice for the whole app, kept across restarts, in every open Log Space at once. Kept like `INSPECTOR_PRETTY` (`REMEMBERED` in `log_core/src/prefs.rs`, no row in Settings); values there are off unless kept, so the key says "hidden"
- [ ] It is not part of a Log Space's or a shared set of view settings: importing one does not change it
- [ ] A "Columns: Toggle Line Numbers" Command is in the Command Palette, with no Shortcut set, and agents can call it over MCP (`view/cmds.rs`, `columns()`; `tests/registry_order.txt`)
- [ ] Only what is drawn changes: Bookmarks, copied text and anything else that names a line keep its number
- [ ] `CONTEXT.md` says in **Gutter** that its numbers can be hidden and the rest stays; ADR-0052 gets a dated note about the row
- [ ] Headless tests: off in both views; selecting and bookmarking while off; the choice kept after a restart; the columns lined up after each switch

## Comments

2026-12-24. The place (Columns panel, not Settings) keeps Settings at the rows the user accepted, and is where one looks for what a row shows.
