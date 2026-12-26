# 02: A Device tab in a window of its own

Status: ready-for-agent
Type: task
Blocked by: 01

**What to build:** "Open in New Window" on a Device's tab, by the rules of the PRD. The Shell, its connection and its Transfers go on through the move, both ways.

- The window holds what the tab has in the main window: the Shell or Device Settings, the Device's status bar, and its right dock (Files, Transfers).
- ⌘⌥1, ⌘⌥2 and ⌘⌥B work in the window, on its own dock, and do nothing to the main window.
- A double click on the Device in the dock, and Quick Connect, bring the window forward on the Shell, connecting as today.
- **Close Tab** in the window asks what the tab's × asks (a command running in the Shell, files not uploaded), in the window. Closing the window asks nothing: the Device stays connected.
- With the Device in a window, the main window's status bar and right dock are those of what the main window shows.

**Where:**
- `lib.rs` draws a Device's status bar and right dock from `devices::shown(w)`, which follows `Ws::page`. The window calls the same `devices::status_bar::status_bar`, `devices::right_dock` and `devices::tab::center` with its Device's name.

**Watch out:**
- The keys in `devices/tab.rs` `center` return early unless `devices::shown(w)` is this Device. In a window that is never true.
- The dock's width, splitter and room come from the main window's layout (`bottom::dock_w`, `docks_hidden`, `dock_splitter`; `Ws::dock_hidden`, `Ws::dock_front`). The window needs its own room, and must not hide or resize the main window's docks.
- Two Shells may now be on screen at once. `Palette::terminal` and `over_terminal_keys` (`palette/keys.rs`) hold one Terminal with the keyboard: check which window the keys over a shell go to.
- The Shell is resized by its new window. A program such as `vim` or `top` must redraw, and the scrollback must stay.
- The close questions are drawn at the tab's × (`devices::ending_at(.., EndFrom::Tab, ..)` in `shell/tab_bar.rs`), as is Delete Device…: the head of the window has the tab with its × (ticket 01), so they should show there: check it. `edit::ask_before_close` calls `show_page`, which now brings the window forward.
- Sign-in, host key and other questions while connecting, and those of a Test (`devices::test_questions`, an overlay of the main window in `lib.rs`), show in the window of the Device, not behind the main one.
- `devices/title_item.rs` leaves the Device in front out of the title bar's Transfers. One in a window is not in front: decide whether its Transfers are said twice.
- A rename of the Device (`rename_page`) and its removal, with the window open.
- `set_interval` in `center` (Files follow the Shell's folder) runs once per Device, not twice, after moves.

**Docs:** specs `device-connection` and `device-files-browse`; the ADR if a decision changes.

- [ ] `top` running: into the window and back, still running, redrawn at the new size, scrollback kept
- [ ] A download goes on through both moves
- [ ] Closing the window leaves the Device connected; Close Tab disconnects it, after asking when a command runs
- [ ] ⌘⌥1, ⌘⌥2, ⌘⌥B act on the window they are pressed in
- [ ] Two Devices, one in each window: typing goes to the right one; Ctrl+W in the Shell deletes a word on Windows and Linux
- [ ] The main window's docks keep their widths while the window's dock is resized
- [ ] A lost connection reconnects in the window, and its questions show there
- [ ] Rename and Delete Device… with the window open
