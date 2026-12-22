# 06: Ticking a Filter Value from the keyboard loses the focus

**Type:** AFK. **Status:** needs-triage. **Blocked by:** None. Found 2026-12-22 by a headless test (Tab, Space, Tab, Space ticks only the first value).

`filter/panel.rs` builds the whole value list in one `dynamic` that reads the Filter, so a tick makes every row again and the focused box is gone. The next Tab starts at the top of the window. The Scope's lists in `shell/right_dock.rs` are built the same way.

- [ ] A row's tick is read inside the row (or the rows are kept by key), so Space then Tab goes on to the next value
- [ ] The test in `tests/views/filter_values.rs` ticks two values with Tab, Space, Tab, Space
