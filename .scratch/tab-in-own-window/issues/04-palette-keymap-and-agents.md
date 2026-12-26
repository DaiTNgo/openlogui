# 04: Command Palette, Keymap and agents

Status: done
Type: task
Blocked by: 01, 02, 03

**What to build:** the move is a Command, and agents know about the windows.

- **Move Tab to New Window** in the Command Palette and on the Keymap page, for the tab in front, named after the Bottom View's "Move Terminal to a New Window". No default Shortcut. On a log tab, Settings or a Log Format it is refused and says why.
- `get_state` says which of its `pages` are in windows. Its `shown` stays the main window's.
- An agent can move a page to a window and back, at the level it needs to close one.

**Watch out:**
- The MCP `close_tab` without a target closes the page in front in the main window (`mcp/groups.rs`), and must never take one in a window for it.
- A Command added changes `tests/registry_order.txt`. The lines ticket 01 put in `tests/menu_items.txt` now name the Command.
- An agent moving a tab must not take the keyboard from the user.

**Docs:** specs `command-palette` and `mcp-server`.

- [x] The Command moves the tab in front, and is refused with the reason on the others
- [x] A Shortcut given on the Keymap page works
- [x] `get_state` before, during and after a move
- [x] `close_tab` with a page only in a window: nothing in that window closes
- [x] The registry and menu lists are updated on purpose

## Comments

- Tests: `tests/terminal_commands/tab_window_commands.rs`.
- Commands `workspace.tab_window` (Keymap `tabs.to_window`) and `workspace.tab_back` (agents only: the user has Back to Tab and ⌘W). Both take `kind` and `name` as get_state gives them.
- Also in the macOS menu bar, under Window: every Command of the Keymap is in a menu or says why not.
- A window an agent opens has `activate: false`. That a real one leaves the keyboard alone is only tested headless.
