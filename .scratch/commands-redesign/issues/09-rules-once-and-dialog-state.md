# 09: Each rule once, and one value per dialog

**What to build:** no change to see. The rules of the area are written once and a dialog's state cannot contradict itself.

**Blocked by:** 07, 08

**Status:** done

- [x] One check for a command's name (letters, digits, - and _; not taken) for New Command, Rename and "Save this line as a command", with one wording; the character rule in `model.rs`, used by its reader too
- [x] `vars_of` and `args_for` in `model.rs` with their tests (ADR-0048 R3: what needs no `Ws`); New Command uses `args_for` instead of its own copy
- [x] `actions::create_set(w, name, devices)`, called by the dialog and by `commands.add_set`; the dialog no longer builds JSON for a palette Command
- [x] `CmdText: From<&TermCmd>` in place of three field by field copies; `project_root` and one `file_name` used everywhere; `add_command` and `import_file` share `try_change`'s way of writing, restoring and logging
- [x] The Set dialog's state is an enum, New (with the command that moves into it) or Edit (the Set); New Command's is one optional value. The text of a field may stay a signal of its own, as in Devices
- [x] No disk in a screen (R7): `set_menu.rs` does not ask whether the file exists
- [x] No trait or layer added for this

## Comments

2026-12-25. From the review before the merge. Kept as they are: `row_end` and `dock_filter` in the kit, the one menu of dock and tab, `set_menu.rs`, `groups()`, the state of the run button.

2026-12-25. Done. Whether a Set's file is there is read with the Set (`CmdSet::made`).
