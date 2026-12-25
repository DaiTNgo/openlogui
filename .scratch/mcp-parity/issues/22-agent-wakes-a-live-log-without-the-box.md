# 22: An agent wakes a Live Log Space without its Devices' box

**Type:** AFK. **Status:** done, in local main (2026-12-25). **Blocked by:** None.

A Dormant Live Log Space connects to its Devices again when its tab shows or goes on Watch. For an agent that needs Allow devices and every Device's box (`live::space_group::gate_reopen`). `workspace.show`, `workspace.switch_tab`, `workspace.next_tab`, `workspace.prev_tab` and `open_tab` ask for it. Read in the code, not reproduced:

- [x] `live.watch` on a Dormant tab (gated in `watch::set_watch`; no test of its own).
- [x] Commands that close the user's tab and so show the one beside it: `workspace.close_tab`, `workspace.close_other_tabs`, `workspace.remove_log_space`.
- [x] `edit.undo` that brings back a closed Live Log Space.
- [x] Each has a test like the one in `tests/terminal_commands/agent_devices.rs`; or one gate where a Live Log Space wakes, which knows who acts (`ws::toast::agent_acts`).
