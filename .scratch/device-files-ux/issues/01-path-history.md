# 01: Path bar history

**Status:** ready-for-agent

See `../PRD.md` › Path history. Code: `crates/log_nsh/src/devices/files/path.rs` (`suggestions`, `path_row`, `edit_path`); the history is stored with the Device (not in Project data).

## Done when
- A path opened from the path bar is stored per Device (max 20, newest first, no duplicates), survives restart, and is not copied by Duplicate Device.
- Not stored: folder double click, breadcrumb, Up, failed paths, anything an agent does.
- Empty/focused bar lists history; typing lists matching history first (`Lucide::History`, text label) then folders; one keyboard list.
- `Lucide::X` / `Shift+Delete` removes one entry; no Clear all.
- Tests (`cargo test --test <name>`, related only): record rules, cap and dedupe, ordering of `suggestions` with history, removal.
- Add **Path History** to CONTEXT.md (one line, under Device Files) and the icon to the icon vocabulary.
