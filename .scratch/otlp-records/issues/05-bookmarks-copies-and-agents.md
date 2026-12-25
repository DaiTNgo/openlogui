# 05: Bookmarks, copies and agents know records; `+N` goes

**What to build:** what is outside the grid speaks of records too, and what stood in for them is removed.

**Blocked by:** 01, 03.

**Status:** ready-for-agent

- [ ] Copy, Copy as file and exports give the record's text, one line each. A Bookmark export says "12, record 3 of 8"
- [ ] Bookmarks kept with a Log Space before this change: those of a file with split lines are moved to the first record of their line, once. If the old place cannot be told, they are not put on another line in silence: say so where the Bookmarks are listed
- [ ] New ones keep the row and find it again after a restart and after the Scope changes
- [ ] Agents (log_nsh and log_mcp): a row has `line`, the line's number in the file, and `record: {n, of}` when the line was split; `more_records` goes. The tools' descriptions say it
- [ ] `more_records`, the `+N` chip, `MORE_W` and their tests are removed, with the lines about them in the spec
- [ ] The current row stays when a new Scope is applied (`spaces/keep_line.rs` goes by line number: several rows now share one)
- [ ] Tests for each
