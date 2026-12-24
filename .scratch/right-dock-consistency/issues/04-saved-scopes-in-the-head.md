# 04: Saved Scopes in the head, like the Highlight Template

**What to build:** a saved set is picked the same way in both panels. Saved Scopes moves from a blue text row in the Scope's body to a dropdown in its head, the same component and place as the Highlight Template picker.

To make room, and because the Filter already has it, "Show all lines" becomes an on/off icon button, with the icons of the Filter's Pause and Resume. Today the button goes away once the Scope is off and the head has nothing to turn it on again.

**Blocked by:** 01, 02

**Status:** ready-for-agent

- [ ] The Scope's head has the Saved Scopes dropdown, with the look and place of the Template picker; the row in the body is gone
- [ ] It names the Saved Scope that matches the conditions now, else "Saved Scopes"; a long name is cut, with the whole name in a tooltip
- [ ] Its menu is unchanged: save the current Scope, then each saved one with its own submenu; the name field still opens in the panel for saving and renaming
- [ ] Screen readers hear that it opens a menu
- [ ] The on/off button shows while the Scope has conditions. Off: every line is kept from then on, the conditions stay, the head says "2 on · off". On: the conditions apply again
- [ ] Turning it on follows ADR-0040 as any narrowing does: files are read again, lines held outside stay until dropped; ⌘Z takes either press back
- [ ] The button's tooltip says "Show all lines" or what turning it on does; the agents' `scope.show_all` Command still works
- [ ] At the narrowest dock width nothing in the head overlaps or is pushed out, with a Saved Scope named, conditions on and "Clear all" showing
- [ ] Headless tests: save, apply and rename from the head; off then on again

## Comments

2026-12-24. Design accepted by the user: https://claude.ai/artifact/KnFh9GAu2x1sDAZZuYPFUH (private to them). Head, from the left: name, count, dropdown, "Clear all", on/off. At 240 pt the dropdown gives way first (its name is cut to about three letters): accepted.

2026-12-24 (from 02): a Scope that is off with only unticked sources has no "Clear all" any more, so until this ticket only a tick in Sources turns it on again.
