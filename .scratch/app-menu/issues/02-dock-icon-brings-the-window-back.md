# 02: A press on the Dock icon brings the window back

Status: ready-for-human
Type: task
Blocked by: None

**Problem, not confirmed:** the app never calls `on_reopen`. NSH keeps a macOS app running after its last window is closed (`applicationShouldTerminateAfterLastWindowClosed` is false), and says of `on_reopen`: "The app opens or focuses the window it wants; nothing shows implicitly." Its macOS backend may start the app again by itself in some of these cases (`dock_reopen`), so look before changing anything.

**First, in the app,** note what a press on the Dock icon does when the window is:

1. closed with the red button;
2. minimized;
3. behind another app's windows.

**Then,** only where it does not come back: register `on_reopen` where `lib.rs` installs `install_open_files`, and open or focus the window `main`.

- [ ] The three cases are written in the Comments, before and after
- [ ] In each, one press shows the window; there is never a second one
- [ ] The Log Spaces and tabs are those from before the window was closed, and a Live Log Space still reads
- [ ] A log file opened from Finder while the window is closed shows it too
- [ ] If all three work already: `wontfix`, with what was seen

## Comments

**2026-12-25: decided from the source, not from the app; code and headless tests written, nothing compiled or run.** Branch `claude/app-menu-c826ee`. Every box stays open until someone looks.

Read in nsh-platform-macos 0.11.0 (`src/app.rs`, `dock_reopen` and `applicationShouldHandleReopen`) and nsh-core 0.11.0 (`element/desktop.rs`). The handler always answers false, so AppKit does nothing of its own. With the app running, nsh only sends `Reopen` to the app's `on_reopen` listeners. It starts the app again only when its engine or runner is gone, which closing the window does not do.

| The window is | Before, by the source | After, as written |
|---|---|---|
| closed with the red button | does not come back: `main` counts as closed and nobody opens it | opens again |
| minimized | does not come back: nsh does not restore it | restored and focused |
| behind another app | comes forward: macOS activates the app, not nsh | the same, nothing added |

**What was written**

- `src/shell/main_window.rs`: whether `main` is open, and `show`. `on_reopen` calls it, on macOS only. The window has one id and one `open` signal, so there cannot be a second `main`.
- The Log Spaces, tabs and Live reading live under the app's root, not the window's, so they go on while it is closed.
- A file opened from Finder sends `Reopen` too, so it shows the window.
- The menu follows the window (`shell/app_menu.rs`): see the last Comment of 01.
- `tests/views/app_menu.rs`: closed and back once, with its tabs and lines; a Live Log Space over a close; an Open item with the window closed; a Bottom View window of its own.

**Look at this first in the app:** with no window on screen, nsh also shows its own empty host window (`show_host`) on a press on the Dock icon. By the source it is borderless and has nothing in it, and the app cannot stop it. If a blank second window shows, that is why, and it is for nsh to fix.

**Still to run**

- `cargo nextest run --test views app_menu` and `bottom_view`.
- In the app: the three cases, the file from Finder, and where the window opens again. It opens at its default place and size, since `main` does not keep its bounds.
- The minimized case has no headless test: `nsh-testing` has no step that minimizes a window.

**2026-12-25, after the merge of the four branches:** compiled. Headless, a closed window comes back once with its tabs, and a Live Log Space reads on. Left, in the app: the three cases, a file opened from Finder, and whether nsh's empty host window shows beside ours.
