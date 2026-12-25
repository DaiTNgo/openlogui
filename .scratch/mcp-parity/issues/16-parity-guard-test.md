# 16: Guard test: no user action without a Command

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** 01–15 (or start with them all in the allow-list and shrink it).

A test already fails for a Command that asks and has no `args` (ADR-0025). Nothing fails when a new button, menu item or drag has no Command, which is how the gaps of this survey grew.

- [ ] Test: every `keymap::Command` has a palette Command or a line in an allow-list with the reason.
- [ ] Test: every menu `Item` built in actions.rs, live/ui.rs, tab_bar.rs, marks.rs (context menus) carries a Command id (menus run Commands instead of their own closures), or is in the allow-list.
- [ ] The allow-list holds the "by design" items of README.md with their ADR, so a reviewer sees why.
- [ ] mcp/NOTES.md and the `INSTRUCTIONS` text name the new `include` keys and read Commands.

## Comments

**2026-12-25:** the Keymap half is there: `tests/terminal_commands/agent_commands.rs` fails for a Keymap command with no Command. No test was found for menu items. The items in tickets 17 and 18 are the kind of gap it would have caught: they are in `commands/cmd_menu.rs` and `commands/set_menu.rs`, which should be on the list of files above.
