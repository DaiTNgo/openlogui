# 02: A press on the Dock icon brings the window back

Status: ready-for-agent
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
