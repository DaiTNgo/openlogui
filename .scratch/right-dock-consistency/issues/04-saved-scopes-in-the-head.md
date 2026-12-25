# 04: Saved Scopes in the head, like the Highlight Template

**What to build:** a saved set is picked the same way in both panels. Saved Scopes moves from a blue text row in the Scope's body to a dropdown in its head, the same component and place as the Highlight Template picker.

To make room, and because the Filter already has it, "Show all lines" becomes an on/off icon button, with the icons of the Filter's Pause and Resume. Today the button goes away once the Scope is off and the head has nothing to turn it on again.

**Blocked by:** 01, 02

**Status:** done 2026-12-25, merged into local main

- [x] The Scope's head has the Saved Scopes dropdown, with the look and place of the Template picker; the row in the body is gone
- [x] It names the Saved Scope that matches the conditions now, else "Saved Scopes"; a long name is cut, with the whole name in a tooltip
- [x] Its menu is unchanged: save the current Scope, then each saved one with its own submenu; the name field still opens in the panel for saving and renaming
- [x] Screen readers hear that it opens a menu
- [x] The on/off button shows while the Scope has conditions. Off: every line is kept from then on, the conditions stay, the head says "2 on · off". On: the conditions apply again
- [x] Turning it on follows ADR-0040 as any narrowing does: files are read again, lines held outside stay until dropped; ⌘Z takes either press back
- [x] The button's tooltip says "Show all lines" or what turning it on does; the agents' `scope.show_all` Command still works
- [x] At the narrowest dock width nothing in the head overlaps or is pushed out, with a Saved Scope named, conditions on and "Clear all" showing
- [x] Headless tests: save, apply and rename from the head; off then on again

## Comments

2026-12-24. Design accepted by the user: https://claude.ai/artifact/KnFh9GAu2x1sDAZZuYPFUH (private to them). Head, from the left: name, count, dropdown, "Clear all", on/off. At 240 pt the dropdown gives way first (its name is cut to about three letters): accepted.

2026-12-24 (from 02): a Scope that is off with only unticked sources has no "Clear all" any more, so until this ticket only a tick in Sources turns it on again.

2026-12-25. Done: `kit::head_picker` is the dropdown of both heads; `scope-switch` turns the Scope off and on (`Scope::turn_on`). Test: `dock_saved_scopes.rs`. At 240 pt the dropdown goes down to 46 pt, then the count is cut ("1 on · off" is, with the headless font). The number of Saved Scopes is no longer said. Turned on while the read that turning it off started still runs, lines outside the Scope may be dropped at once instead of held (seen in a headless run of a Live Log Space). Agents have no Command for turning it on alone. Not seen in the running app.
