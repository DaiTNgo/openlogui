# 04: Bookmarks lists do not pile up

Status: done
Type: task
Blocked by: none

**What to build:**

- "Close other lists" and "Close unused lists" in the right-click menu of a list's tab, next to "Close list". One ⌘Z brings all of them back, with names and Bookmarks, as for one list today.
- + (and the Palette's New Bookmarks) goes to the open list instead of making another when that list is empty here and has no name of its own.

**Watch out: "unused" is not "empty here".** Lists are the whole app's; Bookmarks are a Log Space's. A list with nothing in the Log Space shown can hold Bookmarks of another, open or closed (`SpaceEntry::bookmarks`). Closing it would lose its name, and the list comes back unnamed when that Log Space opens (`marks/kept.rs`). Unused means no Bookmark in any Log Space, open or kept, and no name given by the user. The same goes for the check of +.

Numbers are not reused or changed: kept Bookmarks point at their list by it.

- [x] A list used only by a closed Log Space is not closed by "Close unused lists"
- [x] A named empty list is not closed by it
- [x] One ⌘Z undoes each of the two commands
- [x] + pressed five times on an empty unnamed list leaves one list
- [ ] The two commands are in the Palette and open to agents (MCP parity) (no test yet: 09)

## Comments

2026-12-25. Built in the main checkout. Tests: `views/bottom_many_tabs.rs`, `live/live_tab_scroll.rs`.
