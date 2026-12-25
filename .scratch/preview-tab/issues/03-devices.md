# 03: Devices in the Preview Tab

Status: done
Type: task
Blocked by: 01, 05

**What to build:** a click on a Device in the Devices dock opens its Settings in the Preview Tab. A double click connects as today, and keeps the tab.

- It becomes a kept tab when a field of its Settings is changed, or when it connects by any way: Connect in the tab, Test excluded.
- A Device just added, and one opened from the title bar, a question or a link, opens kept.
- **Keep Tab** is in its tab's right-click menu (ticket 05) while it is a preview.

**Watch out:**
- Closing a Device's tab is its disconnect: the Effect on `w.pages` in `devices/conn.rs` calls `tab_closed`, which also drops the drafts of the form. So the guard is asked before the page leaves `w.pages`. It holds the tab when the Device is anything but `Conn::Off`, has a draft, has a file edited and not uploaded, or a Test runs.
- A Device can be connected without its tab: `connect_quiet`, for a Terminal Command. Looking at its Settings and then at another Device must not cut that command. The guard on `Conn` covers it; test it.
- The first press of a double click opens the preview, the second connects: it must be the same tab, and the row must stay the same view in between.
- What `ask_before_close_page` would ask about must never come up from a replace.

- [x] Three Devices clicked: one tab, on the third's Settings; nothing connected
- [x] A Device, then a log: the log takes the same tab, and the other way round
- [x] A double click connects in one kept tab
- [x] A field changed, then another Device clicked: both tabs there, the change still in the first
- [x] Connected, connecting, and lost: never replaced
- [x] Connected by a running Terminal Command: looked at, then left; the command runs on
- [x] No question appears from a replace
- [x] Spec `device-connection` and `CONTEXT.md` updated; the `devices_files` tests of the dock and tabs pass

## Comments

- `ws::preview_page` (page takes the place) and `spaces/show.rs` (log takes the place); `shell/keep_worked.rs` decides what is work; `devices::tab_work` says it for a Device.
- A Test holds the tab without keeping it: the next thing opens beside.
- A Device connected without its tab, for a Terminal Command, is kept as soon as it is looked at: its `Conn` is not Off. Tested in `terminal_commands/commands.rs`.
- An edited file not uploaded needs a connection, which has kept the tab by then.
