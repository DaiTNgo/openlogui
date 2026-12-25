# 02: Command Sets as a tree

**What to build:** the list reads like Log Spaces. A Set is a row with a chevron, its commands stand one step in, and only the command whose tab shows is colored. The user's own commands come before the built-in ones.

Today Set names are upper case captions, the Project's in green; every command name is bold blue with a green ▷; the grey after a Set's name is too faint to read on the dock's ground; no row shows which command is open; and an empty Set tells the user to open some command and choose the Set there.

**Blocked by:** 01

**Status:** done 2026-12-25 on `claude/commands-redesign`, merged into local main

- [x] Order: the Project's Set, the named Sets, My commands, Built in. Which command wins when two share a name does not change
- [x] A Set's row: chevron, its name as written, where it is limited in muted text, the number of its commands at the end. "every Project" is not said; the Project's Set shows `.logviewer/commands.toml`
- [x] A press on the row folds and unfolds it, and screen readers hear which. Folded Sets stay folded while the app runs, as folded Log Spaces do; nothing is written for it. An empty Set has no chevron and shows 0; the "Empty. …" line is gone
- [x] While the filter has text, every Set with a match is unfolded and Sets without one are left out; clearing it brings the folding back
- [x] A command's row: `/name` and its values in mono, regular weight, no ▷; its Shortcut and its pin at the end. The one whose tab shows has the selected ground and color of a Devices row
- [x] Under the pointer or with the keyboard focus the end of a row becomes two buttons in the same slot, so nothing else moves: a Set has + ("New command in …") and ⋯, a command has ▷ (Run) and ⋯. Built in has none
- [x] + adds the command to that Set
- [x] A click edits, a double click runs, a right click opens the menu, as today; the tooltip still says so, and why a command cannot run here
- [x] A command hidden by another of the same name stays faint and says by which
- [x] Muted text on the dock's ground reaches 4.5:1 in the light and the dark One theme
- [x] Files that could not be read are still said, with "Open …"
- [x] A keystroke in a Script still does not make the rows again (`without_steps`)
- [x] Headless tests: order, folding, folding with a filter, the selected row, + in a Set, no movement on hover

## Comments

2026-12-25. Frame 1 of the design. Until ticket 03 a Set's ⋯ opens today's card under the row. The rows of `shell/left_dock.rs` (chevron, indent, ⋯ in the slot of the dot) are the model: share them through the kit rather than copy them.

2026-12-25. Done. `kit::row_end` is the slot that turns into the buttons. Contrast was computed from the One theme: muted text on the dock's ground 5.96 light, 5.68 dark; on the selected row, whose colors are a Devices row's, muted text is 4.07 in dark. The dark dock was seen in the running app.
