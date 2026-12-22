# 05: Log Space dock and menu, the user's tab

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None. (Parts touch `.scratch/agent-group-mcp/issues/01`.)

- [ ] `workspace.show {space, file?}`: open an existing Log Space or file in the user's tab (left_dock.rs:332/:394 `open_entry`), `workspace.switch_tab {index|space}` (tab_bar.rs:329). Target `user` only.
- [ ] `log_space.move {space, index}` (left_dock.rs:368), `log_space.move_file {space, file, index}` (actions.rs:389).
- [ ] `log_space.set_row_order {as_received|by_time|by_file|auto}` (actions.rs:46/:72), `log_space.rotated_numbering {on}` (:54/:79), `log_space.sort_files {added|name}` (:58/:408).
- [ ] `log_space.locate {file, path}` for a missing file (actions.rs:246/:345).
- [ ] `log_space.reload` also reloads Remote Copies from their Device (actions.rs:243/:266), needs Allow devices.
- [ ] `log_space.open_file_alone {file}`: open a file in a new Log Space keeping its format (actions.rs:271).
- [ ] `live.reconnect` (tab menu Reconnect, tab_bar.rs:464 → live/mod.rs:2057 `retry_space`).
