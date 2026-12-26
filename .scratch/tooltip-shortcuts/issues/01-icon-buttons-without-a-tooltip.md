# 01: Icon buttons that say nothing on hover

Status: done
Type: task
Blocked by: none

Found by reading the code on 2026-12-26, after the fixes in `../inventory.md`. Not checked in the running app.

An icon alone whose meaning cannot be guessed gets a tooltip. These have only an accessible name (`no_tip()`):

| Button | Where | Tooltip |
|---|---|---|
| Clear (eraser) | `live/ui.rs:63` | its name |
| Watch (eye) | `live/ui.rs:478` | its bound name, On or Off |
| Pause / Resume Filter | `filter/panel.rs:70` | its name (the Scope's same button, `shell/right_dock.rs:126`, has one) |
| Pin to the ruler | `highlight/panel.rs:777` | its name |
| Columns of Device Files | `devices/files/menus.rs:43` | "Columns" |
| Change shortcut, in the Command Palette | `palette/card.rs:287` | its name |
| Clock Offset − and + | `live/sources.rs:469` | its name |
| › of an Archive | `live/open_picker/local.rs:313` | "Pick files inside" / "Close the archive" |
| × that cancels a Transfer | `devices/files/progress.rs:226` | "Cancel …" (the same × on a finished row only removes the row) |
| × of a highlight | `marks/markers.rs:841` | "Remove the highlight everywhere" |
| × of a hidden pattern in the Scope | `filter/panel.rs:146` | "Show this pattern again" |

**Bug to fix with it:** `Btn::tip()` does not undo `no_tip`, so `remove_btn(…).tip("Leave this line out")` (`live/console/save_row.rs:81`) shows no tooltip. Let `tip()` set `no_tip = false`, as `command()` does.

**Watch out:** Watch is `ibtn(Eye, "", …)` with a bound `name`. Removing `no_tip()` alone gives an empty tooltip: use `.tooltip(tip_live(name))`, as `state_button` does in the same file.

**Leave without one:** the other ×, ⋯, the folding chevrons, the ▾ of a split button, and text buttons whose label says it all (Cancel, Save, Retry).

**Test:** extend `tests/views/tooltip_shortcuts.rs` (Filter's pause, Clear, Watch) and one kit test for `remove_btn(…).tip(…)`.

## Comments

2026-12-26. Done. Tests: Clear, Watch, Pause Filter and the × of "Leave this line out" (which covers `remove_btn(…).tip(…)`, so no kit test of its own). The other tooltips have no test. Not looked at in the running app.
