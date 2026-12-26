# 02: Keys that work but are shown nowhere

Status: done
Type: task
Blocked by: none

These keys are fixed (not in the Keymap), so `key_label` is right. Add them to the tooltip:

| Button | Key | Button at | Key bound at |
|---|---|---|---|
| Options of the Open picker | `mod+.` | `files/picker/parts.rs:124` (only in the accessible name) | `live/open_picker/mod.rs:44` |
| Previous / Next line of this pattern | `shift+n` / `n` | `focus/patterns/details.rs:375` | `focus/patterns.rs:486` |
| Create (New Command) | `mod+enter` | `commands/new_dialog.rs:168` | `commands/new_dialog.rs:101` |
| Add (Add Device) | `mod+enter` | `devices/add_dialog.rs:232` | `devices/add_dialog.rs:171` |
| Compare (its picker) | `mod+enter` | `compare/picker.rs:322` | `compare/picker.rs:292` |

Already shown, leave: n / ⇧n / Enter in Compare (legend at its foot), ⏎ on Open and Follow, ⌘Z beside Undo.

## Comments

2026-12-26. Done. Test: Compare (`Compare  ⌘↩`). The other tooltips have no test. Not looked at in the running app.
