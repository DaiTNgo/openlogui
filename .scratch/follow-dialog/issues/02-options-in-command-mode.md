# 02: Options in command mode shows only what works

Status: done
Type: bug
Blocked by: none

**Now**, with `phungthi$ …` typed (`options` in `live/picker.rs`):

- typing in Folder or in the file field replaces the command with a path: the command is lost;
- "Copy whole once" can be chosen and does nothing: `footer` and `go` follow all the same;
- "Start from" can be chosen and does nothing over SSH: `RemoteCommandSource` is given no start (`log_core/src/device/ssh.rs`);
- "Run a command instead…" is offered while a command is being typed.

**What to build:** for a command, Options shows Devices, the Log Space and its Name, and nothing else. The other rows come back, with their choices as they were, when a path is typed again.

- [x] For a command, Read, Folder · files, Start from and "Run a command instead…" are not there
- [x] Copy chosen for files, then a command typed: Name and the Log Space choice can be used, and Follow follows it
- [x] Back to a path: the Copy and Start from choices are as they were
- [x] Another Device chosen keeps the command (`on_device`)
- [x] The caret stays in the field while the command is typed; a test covers each point above

**Watch out:** `into_row` and `name_row` look at `copy()` alone: for a command they must act as for Follow. The rows must change with the mode, not with each keystroke.

## Comments

2026-12-26: Done with 05. `reads_files` and `copies` in `live/picker.rs` decide for Options, the foot and the button; the same for a Logcat, which had the same bug. Devices went to the head (05).
