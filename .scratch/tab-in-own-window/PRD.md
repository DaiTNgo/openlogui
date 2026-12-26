# A tab in a window of its own

Status: ready-for-agent
Found: 2026-12-26, asked for by the user; the source read at 78e7ff07. Nothing was run or measured.

## What is missing

The center shows one tab at a time. A Device's Shell, what a Command prints, or a Compare cannot stay in sight, on another screen, while a log is read. The Bottom View's parts can already ("Open in new window", a Focus Window).

## Decisions

The user, 2026-12-26: Device, Command and Compare tabs first; tabs of Log Spaces later.

The rest was set while writing these tickets, after the Bottom View's own windows:

- **The tab moves, it is not doubled.** It leaves the tab strip and is in its window only: one place per tab.
- **"Open in New Window"** in the tab's right-click menu. Dragging a tab out of the strip is not built: an NSH 0.11 drag stays in one window (`nsh-core` `drag.rs`).
- **Closing the window never closes the tab.** The tab goes back to its place in the strip, not in front. Closing a Device's tab is its disconnect, and closing a Command's stops its run; a window's red button must do neither.
- **⌘W (Ctrl+W on Windows and Linux) in the window closes the window**, so it does the same. In a Shell on Windows and Linux Ctrl+W stays the shell's.
- **Showing a tab that has a window brings that window forward**: its row in the dock, a link, Quick Connect, a Command run again.
- **The window holds the tab's content**, with what belongs to that tab: a Device's status bar and right dock. No tab strip, no left dock.
- **Close Other Tabs, Close All Tabs, ⌃Tab and ⌘1–⌘9 are the strip's**: a tab in a window is left alone.
- **Windows are not kept across restarts.** A Compare tab comes back in the strip, as today; Device and Command tabs do not come back, as today. `spaces.json` does not change.

## How

- The page stays in `Ws::pages` while it is in a window. `devices::watch_tabs`, `commands/cmds.rs` and `compare/mod.rs` treat a page that leaves `Ws::pages` as closed, and would disconnect, stop the run, or drop the result.
- `Ws` gets which of `pages` are in windows. `Ws::page` goes on meaning "the page in front in the main window", and is never a page in a window.
- All windows share one engine and its signals (`nsh_core::element::desktop::window`), so a page draws from the same state in either place.

## Not in this

- **Tabs of Log Spaces and File Views.** The app has one shown log (`Ws::file`, read in 63 files), which Filter, Search, the current line, the Inspector and the Bottom View follow. A second one needs a View per window, and a new answer to "only the open tab reads" (ADR-0026). It needs an ADR of its own first.
- Settings and Log Format tabs; several tabs in one extra window; tearing a tab off by dragging.

## Tickets

| # | Ticket | Blocked by |
|---|---|---|
| 01 | The window, with Command tabs | – |
| 02 | Device tabs | 01 |
| 03 | Compare tabs | 01 |
| 04 | Command Palette, Keymap and agents | 01, 02, 03 |
