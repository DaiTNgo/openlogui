# 03: A Compare tab in a window of its own

Status: done
Type: task
Blocked by: 01

**What to build:** "Open in New Window" on a Compare tab, by the rules of the PRD, so that the differences stay in sight while one of the logs is read in the main window.

- The result, folds, current row and scroll place stay through the move, both ways.
- `n`, `⇧N` and `Enter` work in the window. `Enter` (open the line) shows it in the main window, and the Compare stays open in its own.
- After a restart the tab is back in the strip, with its place.

**Watch out:**
- `compare/mod.rs` reads the two Log Spaces when `Ws::page` becomes the Compare. One moved to a window before it was read, or put back by Undo, must be read too.
- The actions on "the Compare tab shown" (`compare/cmds.rs` `shown_tab`) look at `Ws::page`. A key or a menu in the window means that window's Compare.
- Opening a line needs the main window: on macOS it may be closed or minimized (`MainWindow::show`).
- Removing a Log Space closes the Compares that use it (`close_using`): the window goes too, and Undo puts the tab back in the strip.
- `SpacesFile::now` writes the Compares and `tab_order`: the place of one in a window must still be written.

**Docs:** spec `log-compare`.

- [x] Into the window and back: same result, folds and row, not read again
- [x] `Enter` shows the line in the main window, also when that was closed (macOS)
- [x] Two Compares in two windows: `n` moves only the one with the keyboard
- [x] A Log Space of it removed: the window closes; Undo brings the tab back
- [x] Quit with it in a window: after the restart it is a tab, in its place

## Comments

- Tests: `tests/views/compare_window.rs`.
- The one list of `Compares` was shared by every tab; each has its own now, with its first row in view (`Compares::new_list`). So a Compare also keeps its scroll place when another tab was in front.
- A main window that was closed opens again with its log at the first line; it is now scrolled to the line selected (`page_windows::to_selected_line`).
- Not seen on a screen: only the headless harness ran it.
