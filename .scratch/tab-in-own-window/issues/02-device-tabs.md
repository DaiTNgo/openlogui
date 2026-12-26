# 02: A Device tab in a window of its own

Status: done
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

- [ ] `top` running: into the window and back, still running, redrawn at the new size, scrollback kept (tested over a played Shell; the redraw of a real `top` or `vim` is not seen yet)
- [x] A Transfer goes on through both moves (tested with an upload)
- [x] Closing the window leaves the Device connected; Close Tab disconnects it, after asking when a command runs
- [x] ⌘⌥1, ⌘⌥2, ⌘⌥B act on the window they are pressed in
- [x] Two Devices, one in each window: typing goes to the right one; Ctrl+W in the Shell deletes a word on Windows and Linux
- [x] The main window's docks keep their widths while the window's dock is resized
- [ ] A lost connection reconnects in the window, and its questions show there (reconnecting tested; a Sign-in Prompt after it not: it is printed in the Shell, which is in the window)
- [x] Rename and Delete Device… with the window open

## Comments

- Tests: `tests/devices_files/device_window.rs`. ADR-0057 has the decisions about the dock, the keys and the Transfers.
- The dock's width in the window is its own while it is open (`bottom::window_dock_w`, `window_dock_splitter`), and starts from the main window's. It is not kept.
- A Test's questions show in the window it was run in (`Devs::test_in`).
- **A rename closed the tab and showed a new one**, which closed its window. It now renames the tab in place, so a tab in the strip keeps its place too.
- What shows a log (Follow, Open a copy) or the Add Device dialog (Duplicate) from the window brings the main window forward: `spaces::list::reveal_tab` and `add_dialog::open` ask for it.
- Not seen on a screen: only the headless harness ran it.
