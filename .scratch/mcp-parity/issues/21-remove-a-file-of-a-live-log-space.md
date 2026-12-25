# 21: Take a file out of a Live Log Space

**Type:** AFK. **Status:** done, in local main (2026-12-25). **Blocked by:** None.

Found by the guard test (ticket 16), by reading the code; not reproduced yet. "Remove from Log Space" on a file of a Live Log Space runs `live::files::remove_file`, which stops following it. The Command `log_space.remove_file` runs `spaces::actions::remove_file` for every kind of Log Space, which reads the others again as a Static one does.

- [x] First a test: `log_space.remove_file` on a Live Log Space of two files. If it already does what the menu does, say so here and only change the list.
- [x] On a Live Log Space the Command does what the menu does: the file is not followed any more, nor again when the Log Space opens again.
- [x] `tests/menu_items.txt`: the `gap: mcp-parity 21` line names `log_space.remove_file`.

## Comments

**2026-12-25, done:** the bug was real: the Command answered `removed` and the file stayed in the Live Log Space. It now runs `live::remove_file`, as the menu does, and counts the files that are followed (a Live Glob is one source that brings several). Test: `tests/terminal_commands/agent_shortcuts_live_files.rs`; a file a Live Glob brought is not in it.
