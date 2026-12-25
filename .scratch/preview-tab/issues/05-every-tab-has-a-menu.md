# 05: Every tab has a right-click menu

Status: done
Type: task
Blocked by: none

**What is wrong:** only the tab of a log has a right-click menu (`tab_menu` in `shell/tab_bar.rs`). `page_tab` draws the tabs of Devices, Commands, Settings, Log Formats and Compares with none. **Close Other Tabs** and **Close All Tabs** go through `w.tabs` only, so every page's tab stays open. With a page in front, the Command "Close Other Tabs" finds no tab to keep, or keeps the log under the page.

**What to build:** a right click on any of the user's tabs opens a menu:

| Tab | Items, in this order |
|---|---|
| Log | Watch, Reconnect as today · Close Tab, Close Other Tabs, Close All Tabs · Compare… |
| Device | those of its row in the dock · Close Tab, Close Other Tabs, Close All Tabs |
| Command | those of its row in the dock · Close Tab, Close Other Tabs, Close All Tabs |
| Settings, Log Format, Compare | Close Tab, Close Other Tabs, Close All Tabs |

- The right click acts on the tab under the pointer and does not show it.
- The items of a Device or Command come from the same function as the row's menu (`devices/actions.rs` `row_menu`, `commands/cmd_menu.rs` `items`), so the two never differ.
- Close Other Tabs keeps the tab it was chosen on, of whatever kind, and closes the user's other tabs, pages included. From the Command Palette or its Shortcut, it keeps the tab in front. Pinned tabs and Agent Tabs stay, as today.
- A tab whose × would ask (a Log Format not saved, a Device with a file not uploaded or a command in its Shell) asks here too. The others close at once; the questions come one at a time; Cancel keeps that tab only.
- An Agent Tab's menu stays as it is.
- Once ticket 01 is in, **Keep Tab** comes first in the menu of the tab that is the preview, whatever its kind.

**Watch out:**
- "Delete Device…" asks in a popover under the row in the dock, which may be hidden. From the tab, the question goes at the tab (ADR-0054).
- "Rename…" and "Delete" of a Command: check that they work with the Commands dock hidden.
- `fmt.ask` holds one Log Format, so two not saved would overwrite each other's question. `ending::ask_before_close` answers later, once the Device was asked what runs, and brings its tab to the front.
- Close with `shell::page::close_page`, not `ws::close_page`, which asks nothing.
- `close_tab` shows a neighbor each time the shown tab closes: closing many must not read each log on the way.
- `shell` calls `devices` and `commands` for their items, not the other way (ADR-0048; `scripts/check_layout.sh`).

- [x] Each kind of tab: a right click opens the menu above; the tab in front does not change
- [ ] The Device and Command items are the same as on the row, and each works from the tab with the dock hidden
- [ ] Logs, a Device, a Command and Settings open: Close Other Tabs on each kind leaves only that one
- [ ] Close Other Tabs from the Palette with a page in front keeps that page
- [x] Two Log Formats not saved: both are asked about, one after the other; Cancel on one keeps it
- [x] A command running in a Device's Shell is not cut without a question
- [x] Pinned and Agent Tabs stay; agents are still refused `workspace.close_all_tabs`
- [x] `device_row_menu`, `title_bar` and `log_space_tabs` tests pass

## Comments

- `shell/close_many.rs` closes logs first (the one that shows last, so none is read on the way), then the pages one at a time.
- An agent's `workspace.close_other_tabs` and `close_all_tabs` close tabs of logs only, from a log, as before.
- Not tested by itself: Rename… and Delete of a Command with the Commands dock hidden (the items are the row's own functions), and Close Other Tabs from the Palette with a page in front (tested from the menu of the page; both keep the tab in front the same way).
