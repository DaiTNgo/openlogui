# 15: Settings lists an agent needs to pick from

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

`theme.select` and `settings.set` take names the agent cannot list.

- [ ] `include: ["themes"]`: names, light/dark, current (theme_ui.rs).
- [ ] `include: ["fonts"]`: installed font families, current (font_ui.rs).
- [ ] `include: ["keymap"]`: every binding, including Keymap ids with no palette Command, and conflicts.
- [ ] `get_state.mcp`: port and running/failed (mcp/status.rs:65) — never the token.
- [ ] `include: ["storage"]`: archives, Unpacked Files, Index Cache, disk use (archives.rs, index_cache.rs, disk_sweep.rs); plus Commands for the cleanups the user has (space_cleanup.rs, disk_sweep.rs) if they are not already Commands.
- [ ] Diagnostics "include full paths" as an arg of `diagnostics.save` (diagnostics.rs:565); Performance Monitor numbers readable (perf_monitor.rs).
