# 09: Other menus close when their row is made again

Status: ready-for-agent

**Type:** bug. **Blocked by:** none

The same cause as 08: nsh closes a native menu when the view that opened it goes. Found by reading every `popup_menu` call; not reproduced yet, in a test or in the app.

## Can close with nothing done by the user

| Menu | Opened by | What makes the view again |
| --- | --- | --- |
| Agent Group (chip, ⋯) | `shell/tab_bar.rs`, `group_menu` | `agent_tabs` reads `w.groups.list()`, which holds `busy`: each call of an agent that starts or ends |
| Agent Tab | `shell/tab_bar.rs`, `tab_menu` | the same |
| Pattern | `focus/patterns.rs`, `row_menu` | the row's item changes with a Live recount |
| Bookmark list tab | `shell/bottom_tabs.rs`, `list_menu` | `tab_row`; the note on `place_menu` says that a Live Log Space that reconnects draws the row anew |
| Focus Tab | `focus/tabs.rs`, `tab_menu` | the same `tab_row` |

## Rare

- A tab of the user (`tab_menu`): the names or the tab shown change, as when an agent renames a Log Space.
- A Command or a Set in the dock (`commands/dock.rs`): the command files or the list of Devices change.

## Do not close this way

- `place_menu` and `all_menu` (Bottom View) and the title bar's menu: already opened under `w.root`.
- A Device in the dock: only its look is drawn again on a change of state, not the view with the menu.
- The Terminal's text (`console_menu`): on the body, not on a line.

## Not settled

- The Line Menu (`marks/selection.rs`, `lines_menu`): the handler is on the outer view of a list row, which stays while the line in it changes. Whether nsh drops it when the row scrolls out of sight as lines pour in needs a test.
- The Column Header, a pinned command, Highlights and a value of a Pattern were not followed to the end.

## What to build

Open these menus under `w.root`, as `place_menu` does, from one helper, so that a new menu gets it too. Move the sidebar's (08), now opened under no owner, to the same helper. What an item does must still be right if the tabs moved while the menu was up: `tab_menu` keeps a place in the list (`i`), not an id.

## Done when

- [ ] A test for each menu of the table: the view is made again while the menu is up, and the menu stays.
- [ ] A test for the Line Menu while a Live Log Space follows.
- [ ] An item of a tab's menu acts on the tab it was opened on, also when another one closed meanwhile.
