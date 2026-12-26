# 03: A Compare tab in a window of its own

Status: ready-for-agent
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

- [ ] Into the window and back: same result, folds and row, not read again
- [ ] `Enter` shows the line in the main window, also when that was closed (macOS)
- [ ] Two Compares in two windows: `n` moves only the one with the keyboard
- [ ] A Log Space of it removed: the window closes; Undo brings the tab back
- [ ] Quit with it in a window: after the restart it is a tab, in its place
