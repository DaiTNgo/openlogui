# 05: Ending a shell asks at the top of the window

**What to build:** the question opens at the control that would end the shell.

**Severity:** medium: only while a command runs. **Blocked by:** none.

**Status:** done, on branch `claude/next-step-in-place`

| Trigger | Now |
|---|---|
| Disconnect, Reconnect in the menu of the Device's status bar (`devices/status_bar.rs:229`, `:235`) | `devices/ending.rs` `ending_ask`: a centered dialog, at the other end of the window |
| New Shell in the tab's menu (`devices/tab.rs:330`), the tab's × | The same dialog |
| Close of a Log Terminal (`live/terminal_panel.rs` `close_ask`) | A centered dialog, though the panel already hangs from its own anchor `t.anchor` |

`devices/delete_ask.rs` does this well for a worse loss (Delete Device).

- [x] A popover at the pressed control, or at the button whose menu held it; Cancel has the focus, as today
- [x] Closing a tab: at that tab. From a shortcut: at the tab too
- [x] Log Terminal: at the panel's button. Its Enter now closes the shell; make it Cancel first, as the Device's dialog is
- [x] The Command "Disconnect" (an agent's) keeps a dialog
- [x] Tests: `devices_files/device_shell_ending`, `terminal_commands/terminal_close`

## Comments

2026-12-25. The owner approved the mockup of 03, 04, 05 and 06. Order: 04, 05, 06, then 01 and 03.

2026-12-25. Done. "Disconnect" is not listed in the palette: the dialog is only for an agent's call. New Shell asks where its right-click menu was opened. Checked by the tests; not looked at in the running app.
