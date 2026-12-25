# 02: A press on the Log Space's name opens its menu

Status: ready-for-human
Type: task
Blocked by: 01

**What to build:** the Log Space's name in the title bar is a button with a small ▾ (`Lucide::ChevronDown`). A press opens the same menu as its row in the Log Spaces dock: `space_menu::menu_items`. No second list of items.

- A Log Space's tab: `Target::Space(id)`. A File View: `Target::File(id, i)`.
- The menu opens under the name, not at the pointer: with the keyboard there is no pointer. `popup_actions` opens at the pointer, so it needs a form that takes a place.
- Right click on the name opens the same menu.
- Settings, a Device and other pages: plain text, no ▾, no hover ground.
- The ▾ always shows, so nothing moves on hover. The name gives way first when room is short; the ▾ is never cut.
- Reached with Tab, opened with Enter or Space, closed with Esc, which gives the focus back. Its accessible name is "api-prod, Log Space actions" and it says it has a popup.

**Watch out:**
- The row is a window drag area: a press on the name must open the menu, not start a drag. The empty part beside it still drags.
- Rename… must work with the left dock hidden.

- [x] Headless: the menu from the title and from the dock's row list the same items, for a Static and a Live Log Space
- [x] Headless: in a File View it acts on that file
- [x] Headless: Rename… from the title, with the left dock hidden, renames the Log Space
- [x] Headless: Enter opens it, Esc closes it and the name has the focus
- [ ] By hand on macOS and Windows: dragging the window by the empty part still works

## Comments

2026-12-25. In main (cbb13d3a). Tests: `views/title_bar.rs`. In a File View the ▾ is on the file's name, which is what its menu acts on. Esc is tested by closing the menu from the test: the native menu takes the key itself. Left: dragging the window by hand on macOS and Windows.
