# 06: Device Variables move to Commands

Status: done
Type: task
Blocked by: none (not at the same time as 03: both edit `live/kept.rs`)

**Why:** "Variables of phungthi · fill {name} in commands" stands under the file list, where it fills nothing: a command typed in this dialog is sent as typed. Only Terminal Commands use Device Variables (`commands/engine.rs`).

**What to build:** they leave Open Files and are edited from the Commands dock.

- "Device Variables…" at the end of the ▾ menu of the Commands dock's head (`add_menu` in `commands/dock.rs`) opens a dialog: a Device to choose, then its name and value rows and "Add variable", moved from `kept::variables`. Same checks (`parse_vars`), saved as typed.
- It opens on the Device of the active tab, else on the first one.
- One line says what they are for: "Write {log_dir} in a command; each Device fills in its own value."
- Open Files no longer shows them.

- [x] Add, change and remove; a name that cannot be kept is said, as now
- [x] Every Device that can have variables today can be chosen, ADB ones too; the stored `package` keeps working
- [ ] Used with the keyboard alone; focus goes back to where it was when the dialog closes
- [x] An open Settings draft of the Device gets the change (`keep_on_device`)
- [x] The last sentence of "Device Variable" in `CONTEXT.md` says the new place
- [x] Their half of `tests/devices_files/open_picker_kept.rs` moves to a test of the new place; `device_variables` still passes

**Watch out:** layout and module order: `scripts/check_layout.sh`. The editor moves to the area of Commands; a feature must not reach back into `live/`.

The place was set while writing this ticket, after the user agreed on "in Commands". Show it to the user before merging.

## Comments

2026-12-26: the user agreed on the ▾ of the Commands dock, from a drawing. `commands/variables.rs`; test `terminal_commands/device_variables_dialog`. Over six rows, the list scrolls. With no Device the item is off and says so. Seen in the app on macOS. Left: the keyboard alone, and where the focus goes on close, not tried by hand.
