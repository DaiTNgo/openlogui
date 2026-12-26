# Follow dialog: say what each part does, and show only what works

Status: done
Found: 2026-12-26, in a UX review of three screenshots by the user; the source read at 9286f881. Nothing was run.

The dialog is Open Files with a Device chosen (`crates/log_nsh/src/live/picker.rs`, `live/kept.rs`, `live/open_picker/dialog.rs`).

## What goes wrong

- Two bugs: Options shows the wrong folder (01), and Options in command mode offers what has no effect and can wipe the command (02).
- "Keep" does not say what is kept; it is repeated on every row and louder than the tick.
- A dimmed `.gz` and a dimmed Follow do not say why.
- `phungthi:` (files) and `phungthi$` (command) cannot be guessed.
- Options repeats the path field (Folder · files) and says "Devices" where one is chosen.
- Device Variables stand under the file list, but a command typed here never fills them: only Terminal Commands do (`commands/engine.rs`).

## Decisions

The user, 2026-12-26, approved a mockup of three screens (redrawn in ticket 05):

- A Device menu and a **Files / Command** switch at the head; the field holds only the path or the command. Typing `phungthi:` and `phungthi$` still works.
- A pin icon in place of "Keep"; the group is "Pinned on <device>".
- `.gz` rows say "Copy only"; the foot's left side always says the next step or what Follow will do.
- Options loses Devices, Folder · files and "Run a command instead…"; "Into" becomes "Add to". In Command it has only Add to and Name.
- Device Variables leave this dialog for Commands. This replaces the part of `.scratch/device-form-ux/issues/05-default-logs-variables-in-open-files.md` that put them here.

Set while writing the tickets, to be changed freely: the exact place of Device Variables in Commands (06), and what the head shows for an ADB Device (05).

## Out of scope

The start list, the files of this computer, and what an agent can do over MCP (`default_logs` and `variables` keep their names).

## Tickets

01 the Folder field shows the folder listed · 02 Options in command mode · 03 a pin instead of Keep · 04 the row and the foot say why · 05 Device menu and Files / Command · 06 Device Variables move to Commands.

01 and 02 come first and stand alone, so the bugs can be fixed without the rest. 05 needs 02 and 04, and removes the row 01 fixes. 03 and 06 both edit `live/kept.rs`: one after the other.
