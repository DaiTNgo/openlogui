# 20: Remove, replace and reset a Shortcut

**Type:** AFK. **Status:** done, in local main (2026-12-25). **Blocked by:** None.

Found by the guard test (ticket 16). `settings.set_shortcut {command, shortcut}` only adds a Shortcut (`Keymap::add`). The menu of a Keymap row also has Replace Shortcut…, Remove ‹key› and Reset to Default: an agent that sets a wrong one cannot take it back.

- [x] An agent can replace all of a command's Shortcuts by one, remove one, and put a command back to its defaults. Suggested: `settings.set_shortcut` takes `replace: true`, and a Command `settings.reset_shortcut {command, shortcut?}` (with `shortcut`: that one goes; without: the defaults again).
- [x] They use the actions of the page (`replace_shortcut`, `remove_shortcut`, `reset_shortcuts` in `settings/actions.rs`), and the answer is the page's note.
- [x] `tests/menu_items.txt`: the three `gap: mcp-parity 20` lines name the Commands.

## Comments

**2026-12-25, done:** `settings.set_shortcut` takes `replace: true`; `settings.reset_shortcut {command, shortcut?}` is new. Run by an agent they do not touch the page's own note nor a recording the user has open. Test: `tests/terminal_commands/agent_shortcuts_live_files.rs`.
