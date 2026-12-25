# 16: Guard test: no user action without a Command

**Type:** AFK. **Status:** done, in local main (2026-12-25). **Blocked by:** 01–15 (or start with them all in the allow-list and shrink it).

A test already fails for a Command that asks and has no `args` (ADR-0025). Nothing fails when a new button, menu item or drag has no Command, which is how the gaps of this survey grew.

- [x] Test: every `keymap::Command` has a palette Command or a line in an allow-list with the reason.
- [x] Test: every menu `Item` built in actions.rs, live/ui.rs, tab_bar.rs, marks.rs (context menus) carries a Command id (menus run Commands instead of their own closures), or is in the allow-list.
- [x] The allow-list holds the "by design" items of README.md with their ADR, so a reviewer sees why.
- [x] mcp/NOTES.md and the `INSTRUCTIONS` text name the new `include` keys and read Commands.

## Comments

**2026-12-25:** the Keymap half is there: `tests/terminal_commands/agent_commands.rs` fails for a Keymap command with no Command. No test was found for menu items. The items in tickets 17 and 18 are the kind of gap it would have caught: they are in `commands/cmd_menu.rs` and `commands/set_menu.rs`, which should be on the list of files above.

**2026-12-25, done:** `tests/terminal_commands/menu_parity.rs` reads the source and wants a line in `crates/log_nsh/tests/menu_items.txt` for each menu item: the Commands that do the same, `user: <why>`, or `gap: <ticket>`. A new item, a line whose item is gone, and an id that is no Command each fail; tried by adding an item and misspelling an id. Menus were not changed to carry ids: the list does the same with no change to the app.

- Not seen by it: buttons and drags, a new value of an item whose label is worked out (one line for all of them), the choices of a `dropdown` field.
- The list says which Commands do the same; that each really does was read in the code, not run.
- `mcp/NOTES.md` is not there any more. `INSTRUCTIONS` names the `include` keys and the Commands that only read.
- Two gaps came out: tickets 20 and 21.
