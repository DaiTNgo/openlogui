# 05: Log Space dock and menu, the user's tab

**Type:** AFK. **Status:** done on a branch, not tested (2026-12-25). **Blocked by:** None. (Parts touch `.scratch/agent-group-mcp/issues/01`.)

- [x] `workspace.show {space, file?}`: open an existing Log Space or file in the user's tab (left_dock.rs:332/:394 `open_entry`), `workspace.switch_tab {index|space}` (tab_bar.rs:329). Target `user` only.
- [x] `log_space.move {space, index}` (left_dock.rs:368), `log_space.move_file {space, file, index}` (actions.rs:389).
- [x] `log_space.set_row_order {as_received|by_time|by_file|auto}` (actions.rs:46/:72), `log_space.rotated_numbering {on}` (:54/:79), `log_space.sort_files {added|name}` (:58/:408).
- [x] `log_space.locate {file, path}` for a missing file (actions.rs:246/:345).
- [x] `log_space.reload` also reloads Remote Copies from their Device (actions.rs:243/:266), needs Allow devices.
- [x] `log_space.open_file_alone {file}`: open a file in a new Log Space keeping its format (actions.rs:271).
- [x] `live.reconnect` (tab menu Reconnect, tab_bar.rs:464 → live/mod.rs:2057 `retry_space`).

## Comments

**2026-12-25:** every Command was already there (`live/space_group.rs`, `live/cmds.rs`). Added: `workspace.show` and `workspace.switch_tab`, run by an agent on a Live Log Space nothing reads, need Allow devices and the box of every Device it connects to again (they needed only Allow control); `open_tab` and a call on a Dormant Agent Tab ask for every Device too, not the first one. Test: `tests/terminal_commands/agent_devices.rs`.
