# 06: Live Log Space menu and Sources

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

Device-touching items need Allow devices + the Device's box (as `live.follow_other`).

- [ ] `live.retry` (live/ui.rs:279).
- [ ] `live.load_more {lines?: n | "all"}` (live/ui.rs:178–184); `live.cancel_load` (:222); `live.back_to_window` (:229); `live.open_in_full` (:204).
- [ ] `live.edit_file {file, path?, device?, start?}`, `live.edit_glob {glob}`, `live.watch_glob {on}` (live/edit.rs:745, live/ui.rs:866/:881).
- [ ] `live.edit_logcat {buffers?, app?, advanced…}` (live/logcat_edit.rs:156, logcat_advanced_ui.rs:235/:290).
- [ ] `live.open_last_boot` (live/android.rs).
- [ ] `live.save_output {path}`: command/browser output as .log (live/mod.rs:2085).
- [ ] `live.set_source {source, on}` and read the Sources list (live/sources.rs:437/:529).
