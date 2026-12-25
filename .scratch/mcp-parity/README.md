# MCP parity: an agent does what the user can

ADR-0025: within the three switches (MCP Server, Allow control, Allow devices + the Device's box) an agent may do what the user can. Today an agent acts only through Command Palette Commands (`run_command`, ~140 ids) and reads through 12 tools (`get_state`, `list_tabs`, `open_group`, `open_tab`, `close_tab`, `read_rows`, `search_rows`, `list_commands`, `run_command`, `get_view_settings`, `apply_view_settings`, `app_logs`). Survey of 2026-12-21: every click/menu/drag handler in crates/log_nsh/src compared with the registered ids and their `args`.

Rule for every ticket: new reach is a Command with `args` (ADR-0025 "Commands take arguments", no tool per feature), except where the agent must READ something no Command returns: then `get_state` gets an `include` key (as `bookmarks`, `highlight_rules`, `settings`, `log_formats` do), or the Command that shows a panel returns its content.

## Already reachable (no work)

- Window: open files / Log Space (`workspace.open`, `workspace.quick_connect`), close tabs, remove Log Space, Settings/Keymap pages, docks and panels (`dock.*`, `panel.*`, `sidebar.toggle_right`), Command Palette, Performance Monitor.
- Log Space: add/remove file, rename, reload (Static), set format.
- View: Search (`search.*`), Filter (`filter.*`, time range), Scope (`scope.*`), columns show/hide/auto-fit all, Go to row/time, next/prev error/warning/bookmark/break, select rows, View Settings copy/paste/apply.
- Focus Pane and Focus Tabs (open/close/switch/find/copy/save/bookmark all), Inspector toggle/pretty, Bottom View placement of Inspector and Terminal.
- Bookmarks create/add/rename list/switch/close list; Markers paint/remove; Highlight rules add/edit/remove/color.
- Live: pause, clear, follow, follow other, load more, watch, copy as one file.
- Compare new/next/previous; Patterns and Traces panels open.
- Devices: add, edit, delete, connect, disconnect, import ssh, transfer, open/follow browser; Terminal Commands `terminal./name`; Commands new/manage/add set/import.
- Settings: `settings.set`, `settings.set_shortcut`, `theme.select`; `diagnostics.save`.
- Read: window/tabs/groups/docks, rows (kept rows, parsed fields), Search count, Filter, Scope, Bookmarks, Highlight rules and templates, Log Formats, Settings values, Devices + unfinished Transfers, status bar text/progress/note, permissions, Commands, app log.

## Kept from agents by design (no ticket)

- Settings › Agents keys, Path/Command prefs, the Device's "Agents may use this Device" box (gate.rs).
- Device Route / Proxy command; SSH password / one-time code; host-key Trust/Refuse.
- Log Terminal and Terminal Log Space control (ADR-0039 exception, `log_terminal.close` included); typing into a Device Shell or the Tab Terminal; any shell text of the agent's own.
- A Terminal Command's "Ask before running" and Connection Types, and a Set's Devices (decided 2026-12-25, ticket 18): they bound what an agent's run may do.
- Saved Scopes; Agent Group chip controls (Follow agent, close group) — the user's.
- Reveal in Finder / Copy path (paths are in `get_state`); Copy MCP config (holds the token).

## Tickets

| # | Area | Kind |
|---|------|------|
| 01 | Navigate, Undo, Keymap ids with no Command | act |
| 02 | View read: counts, selection, markers, inspector, live detail | read |
| 03 | Bookmarks: remove, edit, move, export | act + read |
| 04 | Highlights, Text Highlights, Highlight Templates | act |
| 05 | Log Space dock and menu, user's tab | act |
| 06 | Live Log Space menu and sources | act + read |
| 07 | Open remote files from a Device (picker) | act |
| 08 | Bottom View groups and Focus Tab rows | act + read |
| 09 | Patterns tab | act + read |
| 10 | OpenTelemetry tab | act + read |
| 11 | Compare page | act + read |
| 12 | Log Formats and Plugins | act + read |
| 13 | Device Files, Port Forwards, ADB | act + read |
| 14 | Terminal Command editing | act + read |
| 15 | Settings lists: themes, fonts, keymap, plugins, MCP status | read |
| 16 | Guard test: a UI action without a Command fails | test |
| 17 | Rename a Terminal Command, manage a Command Set | act |
| 18 | Where a command runs, and whether it asks: user only, held by tests | test |
| 19 | Count rows by level, module or time | read |
| 20 | Remove, replace and reset a Shortcut | act |
| 21 | Take a file out of a Live Log Space | act |
| 22 | An agent wakes a Live Log Space without its Devices' box | safety |
| 23 | Live: small bugs found on the way | bug |

Order: 16 last (it needs the others or an allow-list). 01, 02, 03 first: smallest and most used.

17–19 were added on 2026-12-25 from reading the code again. 01–15 were checked box by box and finished the same day; two boxes stay open on purpose (10 `otel.set_reader`, replaced by `log_format.set_reader`; 12 `log_format.delete`, which the app has for nobody).

20 and 21 were found on 2026-12-25 by the guard test of 16. A new menu item needs a line in `crates/log_nsh/tests/menu_items.txt`.
