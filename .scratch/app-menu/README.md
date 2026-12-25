# The macOS menu bar, and the Dock icon (2026-12-25)

The app sets no application menu, so macOS shows only NSH's standard one (app, Edit, Window). The app's own commands and their shortcuts are not in it, and Help's search finds none of them. NSH's Design Guides ("Give desktop apps a complete application menu") and Apple's HIG both ask for them there.

Found by reading the source against the Design Guides; the app was not run.

| Ticket | What | Blocked by |
|---|---|---|
| 01 | The menu bar holds the app's commands | none |
| 02 | A press on the Dock icon brings the window back | none |

## Not in this work

- **Windows and Linux.** NSH does not show the menu bar while the title bar is hidden (ours is), and does not show it on Linux yet. The Command Palette and the app's own controls stay the way there.
- No Dock menu and no Services.
