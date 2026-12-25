# 21: Take a file out of a Live Log Space

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

Found by the guard test (ticket 16), by reading the code; not reproduced yet. "Remove from Log Space" on a file of a Live Log Space runs `live::files::remove_file`, which stops following it. The Command `log_space.remove_file` runs `spaces::actions::remove_file` for every kind of Log Space, which reads the others again as a Static one does.

- [ ] First a test: `log_space.remove_file` on a Live Log Space of two files. If it already does what the menu does, say so here and only change the list.
- [ ] On a Live Log Space the Command does what the menu does: the file is not followed any more, nor again when the Log Space opens again.
- [ ] `tests/menu_items.txt`: the `gap: mcp-parity 21` line names `log_space.remove_file`.
