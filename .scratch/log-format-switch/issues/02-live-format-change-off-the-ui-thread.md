# 02: A Live Log Space changes Log Format off the UI thread

**Type:** task

**Status:** needs-triage

**Blocked by:** None. Do it with `architecture-review/03`, which covers the build but not the Indexing.

## Problem

Two slow parts run on the UI thread on a pick, both under the space's lock:

1. `live/format_clock.rs::set_format` -> `with_space` -> `LiveSpace::apply_format` -> `LiveFile::read_with` -> `IndexedFile::index_now` over every line held, file by file.
2. `tick_space(w, id, true)` -> `prepare`: rows, counts and ruler built again (`architecture-review/03`).

The same in `set_source_format`, `set_source_formats` and `files.rs::file_format_changed`. The window cannot draw, scroll or show progress meanwhile. The default Live Window is 100,000 lines per file; Load more goes up to 2,000,000 (`Limits`), worst on the Cloud PC.

## What to build

- Take the text and new options under the lock, index with the lock let go on a worker, then swap in and add the lines that came meanwhile.
- The last build stays shown until the new one is taken in; it scrolls and reads as usual, and new lines keep coming.
- Progress as in ticket 01 (agreed with the user, 2026-12-24): after about 300 ms the loading bar and "Reading as ‹format›… 42%" show, and counts, ruler and Filter results are dimmed until the new build is in; no spinner or cover over the log. The toast comes when the change is done; Undo works from the pick on. There is no progress on this path today.
- A second pick while one runs drops the first.

- [ ] No `index_now` or `prepare` on the UI thread for a Live Log Space with lines
- [x] Lines received during the change are neither lost nor doubled, and read with the new format
- [ ] ⌘Z works while a change is running
- [ ] A change under 300 ms shows no loading bar; a longer one shows it with a percent that moves
- [ ] Longest frame measured before and after, with 100k and 1M lines held

## Done (2026-12-24, branch `claude/log-format-switch`, not merged)

`live_space/reread.rs` (log_core) indexes with the lock let go; `live/format_clock.rs::format_changed` shows the new format at once.
Files of up to 2,000 lines are still indexed and built on the UI thread. After 3 tries on lines that keep leaving the Live Window, the worker indexes under the lock.
Tests: `live_space::tests::many_lines_read_with_another_log_format_before_they_are_indexed_again`, `live live_log_format` (80k lines).

Left: nothing dims meanwhile; the longest frame was not measured; the Live loading bar has no test.
