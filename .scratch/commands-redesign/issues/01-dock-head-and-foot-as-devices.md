# 01: The dock's head and foot, as Devices has them

**What to build:** switching the left dock from Devices to Commands changes the list, not the frame. The head is the split button of the other two docks, "+ New Command" with a ▾; under it the filter, always there; the list goes down to the bottom of the dock.

Today the head is "6 commands" and a small "+", the filter only comes with more than 15 commands, "+ Add Set" ends the list, the foot repeats what the rows' tooltip says, and what was just added is told in a card over the list instead of the app's own note.

**Blocked by:** None (can start immediately)

**Status:** done 2026-12-25 on `claude/commands-redesign`, merged into local main

- [x] The head is the shared one of `shell/left_dock.rs`, with the same height, margins and split button as "Add Device"; the special case for Commands there is gone
- [x] "New Command" does what "+" does today (ticket 04 changes that)
- [x] ▾ opens a menu like the Devices dock's: "New Set…", "Use a Set from another Project…", "Import Set from file…" (hint `.toml`). Until ticket 03 the first two open today's Add Set panel
- [x] The filter has the look and place of the Devices filter, whatever the number of commands: "Filter: name or description". It matches what it matches today. Nothing found: "No command matches “…”"
- [x] The count, the "+ Add Set" button and the whole foot are gone; dropping a `.toml` on the list still imports it
- [x] A new command and an imported Set are told in the app's note with Undo; the card over the list and its state (`Banner`) are gone. Undo of a new command closes its tab too, from the note and with ⌘Z
- [x] What an import warned about ("/x is hidden by the Project's") is still said
- [x] No text says "+ Add Set" any more (`actions.rs`, `dock.rs`, `tab.rs`): it names the menu item instead
- [x] A headless test compares the head and the filter of the Devices and the Commands dock; the tests on `cmds-new`, `cmds-banner` and `cmds-add-set` follow

## Comments

2026-12-25. Frames 1 and 2 of the design. `Ws::did` pushes an Undo and says the note; `commands::Undo::Files` puts files back but closes no tab today, which the card's Undo did.

2026-12-25. Done. The rows of Log Spaces and Devices were not touched; the filter is `kit::dock_filter`, shared with Devices.
