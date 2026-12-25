# 02: Read what the user sees on a view

**Type:** AFK. **Status:** done on a branch, not tested (2026-12-25). **Blocked by:** None.

`get_state.view` and `read_rows` leave out much of what the Main View, status bar and Inspector show. Add to `get_state.view` (or `include` keys) and to `read_rows` rows:

- [x] Level totals (errors, warnings…) as the status bar shows (grid.rs:1517 `level_totals`, status_bar.rs:73).
- [x] Search position "n of m" (search.rs:598) and the user's Search hit rows (paged).
- [x] Line Selection (`w.marks.lines`, marks.rs:402) and its Δt (time_delta.rs:54).
- [x] Per row in `read_rows` (opt-in `decor: true`): Markers (row, byte range, color; `Kept.markers` marks.rs:331), Text Highlights (`Kept.highlights` :332), which Highlight Rule colors it, Bookmark list numbers.
- [x] Inspector: raw block of the selected line (parent + continuation lines), pretty JSON, time band Δt (inspector.rs:43/:81, time_delta.rs:134). As `include: ["inspector"]` with a `row` arg so an Agent Tab can ask too.
- [x] Columns: order and widths (col_resize.rs), not only shown/hidden names.
- [x] Live: paused reason (Info.paused is `Option<String>`, now a bool, live/mod.rs:209), `unseen`, held/waiting per file, can_load_more, Breaks (rotation/reconnect), reconnect countdown, Follow of an Agent Tab.
- [x] Transfers: also finished ones (speed, saved path, files done/failed) — state.rs:349 filters them out.
- [x] Search history and Focus Find history (history.rs:154).
- [x] What `edit.undo` (01) would undo, as a short label.

## Comments

**2026-12-25:** nearly all was already in `mcp/view_read.rs`, `get_state` and `read_rows`. Added:

- `live.files[].waiting`: the lines each file has waiting while Paused (only the total was there).
- `follow`, `live.unseen` and `selection` are of the tab on screen, an Agent Tab too (they were left out while the user looked at one). For a tab in the background `follow` is null: it does not scroll.
- `live.paused_reason` is now `paused_since`: the app keeps when it was paused, not why.
- A file shown alone gives no Breaks: their rows are the merged view's.
- Tests: `tests/terminal_commands/agent_reads_view.rs`, and `an_agent_reads_follow_new_and_waiting_lines` in `tests/live/live_trim.rs`.

`levels` counts errors and warnings, the two the status bar shows; `rows.count` (19) gives every level.
