# 15: Settings lists an agent needs to pick from

**Type:** AFK. **Status:** done on a branch, not tested (2026-12-25). **Blocked by:** None.

`theme.select` and `settings.set` take names the agent cannot list.

- [x] `include: ["themes"]`: names, light/dark, current (theme_ui.rs).
- [x] `include: ["fonts"]`: installed font families, current (font_ui.rs).
- [x] `include: ["keymap"]`: every binding, including Keymap ids with no palette Command, and conflicts.
- [x] `get_state.mcp`: port and running/failed (mcp/status.rs:65) — never the token.
- [x] `include: ["storage"]`: archives, Unpacked Files, Index Cache, disk use (archives.rs, index_cache.rs, disk_sweep.rs); plus Commands for the cleanups the user has (space_cleanup.rs, disk_sweep.rs) if they are not already Commands.
- [x] Diagnostics "include full paths" as an arg of `diagnostics.save` (diagnostics.rs:565); Performance Monitor numbers readable (perf_monitor.rs).

## Comments

2026-12-25: already there: `themes`, `fonts`, `keymap`, `performance`, `get_state.mcp`, the cache folders of `storage`, `full_paths` of `diagnostics.save`. Added: `storage.unpacked_files` (the Archives opened, the last 50 with their folder, files still there and bytes; `log_core::files::archives::known`), and tests. No Command for a cleanup: the user has none, `spaces/cleanup.rs` and `disk_sweep.rs` run on their own, and Unpacked Files are never deleted by the app (ADR-0028).
