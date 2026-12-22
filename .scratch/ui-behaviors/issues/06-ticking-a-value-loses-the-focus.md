# 06: Ticking a Filter Value from the keyboard loses the focus

**Type:** AFK. **Status:** ready-for-human (done 2026-12-22 on `claude/filter-focus`). **Blocked by:** None. Found 2026-12-22 by a headless test (Tab, Space, Tab, Space ticks only the first value).

`filter/panel.rs` builds the whole value list in one `dynamic` that reads the Filter, so a tick makes every row again and the focused box is gone. The next Tab starts at the top of the window. The Scope's lists in `shell/right_dock.rs` are built the same way.

- [x] A row's tick is read inside the row (or the rows are kept by key), so Space then Tab goes on to the next value
- [x] The test in `tests/views/filter_values.rs` ticks two values with Tab, Space, Tab, Space

## Result, 2026-12-22

Rows are kept by key in the Filter values, the Scope conditions and the Scope values; each reads its own state (`tick_row_live`). Where a press removes the row, `RowFocus` gives the focus to the next one. `tests/views/scope_menu.rs` covers the Scope, through the re-read of the file.
