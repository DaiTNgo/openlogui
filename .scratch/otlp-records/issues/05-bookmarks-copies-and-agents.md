# 05: Bookmarks, copies and agents know records; `+N` goes

**What to build:** what is outside the grid speaks of records too, and what stood in for them is removed.

**Blocked by:** 01, 03.

**Status:** code written 2026-12-25 on claude/otlp-records-05, not compiled

- [x] Copy, Copy as file and exports give the record's text, one line each. A Bookmark export says "12, record 3 of 8"
- [x] Bookmarks kept with a Log Space before this change: those of a file with split lines are moved to the first record of their line, once. If the old place cannot be told, they are not put on another line in silence: say so where the Bookmarks are listed
- [x] New ones keep the row and find it again after a restart and after the Scope changes
- [x] Agents (log_nsh and log_mcp): a row has `line`, the line's number in the file, and `record: {n, of}` when the line was split; `more_records` goes. The tools' descriptions say it
- [x] `more_records`, the `+N` chip, `MORE_W` and their tests are removed, with the lines about them in the spec
- [x] The current row stays when a new Scope is applied (`spaces/keep_line.rs` goes by line number: several rows now share one)
- [ ] Tests for each (open: no test through the running app for the MCP `record` field, Copy as file, or a Scope change with the window open)

**As built:**

- Tests were written, not run. The specs held no `+N` lines to remove.
- A kept Bookmark now holds the line's number and record beside its row (`Saved::at`), and lines with no row (`Saved::lost`). Those show as "no longer held", also lines a Static Log Space's Scope drops; they come back when a later reading has them.
- "Cannot be told" for an old Bookmark: the file has split lines and its Scope dropped a line or a record. The card shows the old place as "no longer held".
- Markers are not saved by log_nsh (they live as long as the run), so nothing was added to `StoredMarker`.
- Agents: tools take rows, so no argument changed; a record is named by its `row`. Chosen columns write the `line` cell of a record as "12, record 3 of 8" in text, and as `line` and `record` in JSON.
- Not done here: `line` in the OpenTelemetry tools' answer (`otel/cmds.rs`, ticket 04's files).
