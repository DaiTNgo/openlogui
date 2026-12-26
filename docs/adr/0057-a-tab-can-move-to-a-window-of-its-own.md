# 0057. A Tab Can Move To A Window Of Its Own

## Context

The center shows one tab at a time, so what a Command prints cannot stay in sight on another screen while a log is read. The Bottom View's parts have had Focus Windows for that; the tabs of the strip had nothing.

## Decision

A tab can be moved into a **Tab Window** with Open in New Window in its right-click menu. Command, Device and Compare tabs can (`.scratch/tab-in-own-window/`).

- **The move is a Command**, Move Tab to New Window, in the Keymap with no default Shortcut. The Shortcuts of Commands are the main window's; a Tab Window does not hear them, but for ⌘W. An agent names the tab (`workspace.tab_window`, `workspace.tab_back`) and reads `in_window` in get_state; `shown` and `close_tab` stay the main window's. A window an agent opens does not take the keyboard.
- **It moves, it is not doubled.** It leaves the strip, and showing it from anywhere brings its window forward.
- **Closing the window gives the tab back**, in its place and not in front. Closing a Command's tab stops its run, and closing a Device's disconnects it: a window's close button must do neither. × on the tab in the window's head closes the tab; Back to Tab stands beside it.
- **⌘W (Ctrl+W on Windows and Linux) there closes the window**, not the tab.
- **The page stays in `Ws::pages`.** Every feature takes a page that leaves it as closed. `ws/windows.rs` knows which pages are in windows; `Ws::page` is the page in front in the main window, never one of them.
- **Close Other Tabs, Close All Tabs, ⌃Tab and the tab numbers are the strip's.**
- **Asked and said where the user is.** A dialog opens in the window it was asked for in; the note of the status bar shows in the window the user is in. What shows in the main window brings it forward. An agent's call moves neither.
- **It is opened beside the app's root** (`open_window`), not in the main window's tree, which a new Theme builds again and which closes on macOS. Off macOS the app ends with its main window, so closing that closes these too.
- **A Device's window has its own status bar and right dock**, with no left dock buttons. Its dock starts as wide as the main window's and is then the window's own: neither resizes the other. The window is never too narrow for both (`WINDOW_WITH_DOCK_MIN_W`), so its dock never yields. ⌘⌥1, ⌘⌥2 and ⌘⌥B act on the window they are pressed in; the letters with Ctrl are the Shell's there, Ctrl+W too.
- **Its Transfers are said in the main window's title bar as well**: its window may be out of sight.
- **Open Line of a Compare in a window shows the line in the main window**, opened again if it was closed (macOS); the Compare stays where it is. Two Compares can show at once, so each has its own list and its own place in it.
- **Not kept across restarts.** A Compare is a tab again, in its place.

## Rejected

- **A tab in two places**: two copies of one form, and "close" would mean two things.
- **Closing the window closes the tab**, as VS Code does: there a closed editor loses nothing that runs.
- **Dragging a tab out of the strip**: a drag of nsh 0.11 stays in its window.
- **Tabs of Log Spaces now**: the app has one shown log (`Ws::file`), which Filter, Search, the Inspector and the Bottom View follow. That needs a View per window, and its own decision about ADR-0026.

## Consequences

- A new way to show a page goes through `ws::show_page`, or it would show one in both places.
- A page that is renamed is renamed in place (`ws::rename_page`): closed and shown again, it would lose its window.
- What a page opens over itself has to be drawn in its window too: its overlay takes the window it is in (`here`).
