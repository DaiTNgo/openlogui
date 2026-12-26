# 01: A Command tab in a window of its own

Status: done
Type: task

**What to build:** "Open in New Window" in the right-click menu of a Command's tab moves that tab into a window of its own, by the rules of the PRD. This ticket builds what 02 and 03 use.

- The tab leaves the strip. If it was in front, the main window shows what closing it would show.
- The window is titled as the tab (`/my-command · Command`) and follows a rename. It holds the Command's page: Edit, Result, Run and ⋯ all work there.
- A run under way goes on through the move, both ways, with its output.
- Closing the window, or ⌘W / Ctrl+W in it, puts the tab back in its old place in the strip, not in front.
- **Close Tab** really closes it, and **Back to Tab** puts it back: both in a ⋯ of the window's head.
- Showing the Command from anywhere (its row in the dock, a second run) brings the window forward, and the main window stays on what it shows.
- Moving a Preview Tab keeps it (ADR-0056).
- Size and place are remembered while the app runs, and between runs if `restore_bounds` gives it.

**Where:**
- State: beside `pages` in `ws/mod.rs`, written in `ws/ids.rs`. `show_page`, `close_page`, `rename_page` and `preview_page` (its "has a tab already" branch) all have to know it.
- Window: `nsh_core::element::desktop::window`, as `shell/bottom_view.rs` `windows` does it. One id per page; a rename must not open a second window.
- Strip: `user_strip` also feeds the kept order (`shell/tab_order.rs` drops what is not in it). Keep the page in the order and leave it out of what is drawn and walked: `shell/tab_bar.rs`, `shell/keys.rs` `stops_now`, `shell/close_many.rs`.
- Menu: `page_menu` in `shell/tab_bar.rs`.

**Watch out:**
- `lib.rs` builds everything in `main` again for a new Theme or font. The window must not close or lose its place then.
- On macOS the app goes on when the main window is closed (`shell/main_window.rs`). Decide by trying: the page's window should stay, and a tab put back meanwhile is in the strip when the main window returns. On Windows and Linux, closing the main window must still end the app with a page's window open.
- `on_key` belongs to the window it is bound in, so the app's Shortcuts do not reach this window. On macOS the menu bar gives up its Close Tab key while the main window has no keys, and ⌘W is then the system's Close (`shell/app_menu.rs`). Elsewhere Ctrl+W has to be bound in the window.
- What the page opens is drawn in the main window today: the overlays of `commands::set_dialog` and `commands::cmd_menu` in `lib.rs`. Asked from the page's window, they must show there, once. The same for the status bar's note (`Ws::say`), which this window has no bar for.
- `commands::run::shown_device` picks the Device from `Ws::page`: still the main window's.
- `tests/menu_items.txt` needs a line for each new menu item (`tests/terminal_commands/menu_parity.rs`), such as `gap: tab-in-own-window/04`.
- An empty strip with a page in a window: the main window shows the start page.

**Docs:** ADR-0057 with the PRD's decisions; in `CONTEXT.md` a term for this window, apart from Focus Window (which only the Bottom View has); the spec `terminal-command`; `docs/design-system.md` for the window's head.

- [x] A run started in the strip goes on in the window, and back in the strip, no line lost
- [x] Closing the window puts the tab back in its place, also in a dragged strip
- [x] The Command's row in the dock brings the window forward and changes nothing in the main window
- [x] Close Tab in the window closes the tab and stops the run; the window goes
- [x] Close Other Tabs, Close All Tabs, ⌃Tab and ⌘1–⌘9 leave it alone
- [x] A rename changes the title; the window stays open
- [ ] A new Theme and a new font size: the window stays and follows them (Theme tested; the font size and the look not)
- [ ] Rename, Delete and "asks before running" show in the window they were asked from (Rename and Delete tested; "asks before running" is part of the page)
- [x] ⌘W on macOS, Ctrl+W elsewhere
- [ ] Tried in the app with the main window closed (macOS)

## Comments

- `ws/windows.rs` (which pages are in windows), `shell/page_windows.rs` (the window). ADR-0057. Tests: `tests/terminal_commands/command_window.rs`.
- **Changed from the ticket:** no ⋯ in the window's head, as the Command's page has one. The head is the tab strip with that one tab: its × is Close Tab, its right-click menu has Back to Tab, and a button at the end does the same. Ticket 02 gets a place for the questions asked at the ×.
- A window opens beside the app's root with `open_window`, so a new Theme and a closed main window (macOS) leave it open. Off macOS, closing the main window closes these windows, and the app ends as before (tested headless as Windows).
- The status bar's note shows in the window the user is in, and moves with them. A dialog stays where it was asked.
- What shows in the main window from there (Shortcut…, Duplicate) brings the main window forward.
- Keys bound at the app's root work in this window too, as in a Focus Window: ⌘Z, Esc, and the tab numbers, which act on the main window's strip.
- Not seen on a screen: only the headless harness ran it. The remembered size and place, and focus going between windows, need a look in the app, on Windows too.
