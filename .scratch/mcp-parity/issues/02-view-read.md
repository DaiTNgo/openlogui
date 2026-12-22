# 02: Read what the user sees on a view

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

`get_state.view` and `read_rows` leave out much of what the Main View, status bar and Inspector show. Add to `get_state.view` (or `include` keys) and to `read_rows` rows:

- [ ] Level totals (errors, warnings…) as the status bar shows (grid.rs:1517 `level_totals`, status_bar.rs:73).
- [ ] Search position "n of m" (search.rs:598) and the user's Search hit rows (paged).
- [ ] Line Selection (`w.marks.lines`, marks.rs:402) and its Δt (time_delta.rs:54).
- [ ] Per row in `read_rows` (opt-in `decor: true`): Markers (row, byte range, color; `Kept.markers` marks.rs:331), Text Highlights (`Kept.highlights` :332), which Highlight Rule colors it, Bookmark list numbers.
- [ ] Inspector: raw block of the selected line (parent + continuation lines), pretty JSON, time band Δt (inspector.rs:43/:81, time_delta.rs:134). As `include: ["inspector"]` with a `row` arg so an Agent Tab can ask too.
- [ ] Columns: order and widths (col_resize.rs), not only shown/hidden names.
- [ ] Live: paused reason (Info.paused is `Option<String>`, now a bool, live/mod.rs:209), `unseen`, held/waiting per file, can_load_more, Breaks (rotation/reconnect), reconnect countdown, Follow of an Agent Tab.
- [ ] Transfers: also finished ones (speed, saved path, files done/failed) — state.rs:349 filters them out.
- [ ] Search history and Focus Find history (history.rs:154).
- [ ] What `edit.undo` (01) would undo, as a short label.
