# 03: New Set and Edit Set are dialogs, a Set's menu is a menu

**What to build:** nothing opens inside the list any more. A Set's ⋯ and a right click on its row open a menu; making a Set and changing where it is used are the same small dialog.

Today both unfold in the middle of the list and push the rows down. "None ticked: every Device" says the opposite of what unticked boxes usually mean, and Devices that can never run a command (a Browser) are offered.

**Blocked by:** 02

**Status:** done 2026-12-25 on `claude/commands-redesign`, merged into local main

- [x] A Set's menu: New Command in this Set…, Edit Set… | Open its file, Export file…, Copy as text | and for a named Set, Remove from this Project, Delete Set. "Open" only when the file is there. Built in has no menu
- [x] New Set (from ▾, "New Set…" of a Move to Set menu, and "Commands: Add Set…" with no name): Name, Runs on, Cancel, Create Set. A name that is taken or cannot be a file name is said under the field, in room kept for it
- [x] Opened from Move to Set, the dialog says which command moves into the new Set, and creating it moves the command
- [x] Edit Set: the Set's name in the title, Runs on, and for a named Set the Projects it is used in, with this one marked. Renaming a Set is not part of this
- [x] Runs on is a choice of "Every Device" and "Only these"; the second shows the saved SSH and ADB Devices as checkboxes. "Only these" with nothing ticked cannot be saved
- [x] What a Set already names and the list does not offer (a `#tag`, a Device no longer saved, one that runs no commands) shows as a ticked row with why; it stays in the file until the user unticks it
- [x] Save writes Devices and Projects at once, as one step of ⌘Z; Cancel and Esc write nothing. A press outside closes a dialog only while nothing was changed, as Add Device
- [x] "Use a Set from another Project…" lists the named Sets not used here, each with its Projects; a press uses it here. With none, the item is disabled and says so
- [x] With no Project open, what needs one says "No Project here yet: …" as today
- [x] `commands.add_set` with a name works for agents as today
- [x] The Set's card, the Add Set panel and their state (`set_menu`, `add_open`, `add_name`, `add_devs`) are gone from the dock
- [x] Headless tests: create, create from Move to Set, edit both parts and undo once, a `#tag` kept, a Browser Device not offered

## Comments

2026-12-25. Frames 3, 4 and 5 of the design. `Kind::runs_commands` says which Devices are offered. `store::set_meta` already takes Projects and Devices in one call. The dialogs go in a file of their own in `commands/`.

2026-12-25. Done. The backdrop rule has no test. Creating a Set from Move to Set is two steps of ⌘Z (the Set, then the move). Moving a command into a Set that has one of that name is now refused; it replaced the other before. Not seen in the running app.
