# 06: Live Log Space menu and Sources

**Type:** AFK. **Status:** done on a branch, not tested (2026-12-25). **Blocked by:** None.

Device-touching items need Allow devices + the Device's box (as `live.follow_other`).

- [x] `live.retry` (live/ui.rs:279).
- [x] `live.load_more {lines?: n | "all"}` (live/ui.rs:178–184); `live.cancel_load` (:222); `live.back_to_window` (:229); `live.open_in_full` (:204).
- [x] `live.edit_file {file, path?, device?, start?}`, `live.edit_glob {glob}`, `live.watch_glob {on}` (live/edit.rs:745, live/ui.rs:866/:881).
- [x] `live.edit_logcat {buffers?, app?, advanced…}` (live/logcat_edit.rs:156, logcat_advanced_ui.rs:235/:290).
- [x] `live.open_last_boot` (live/android.rs).
- [x] `live.save_output {path}`: command/browser output as .log (live/mod.rs:2085).
- [x] `live.set_source {source, on}` and read the Sources list (live/sources.rs:437/:529).

## Comments

**2026-12-25:** every Command was already there (`live/cmds.rs`). Added: `live.load_more` and `live.follow_other` check the Devices' boxes themselves; `live.sources` also lists the Live Globs (`globs`), which `live.edit_glob` and `live.watch_glob` are told by; `live.edit_logcat` and `live.open_last_boot` refuse a buffer name no Logcat has (it was dropped without a word). Test: `tests/terminal_commands/agent_devices.rs`, which also takes out a file a Live Glob brought.
