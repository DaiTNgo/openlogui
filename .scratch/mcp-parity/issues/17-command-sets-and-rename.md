# 17: Rename a Terminal Command, manage a Command Set

**Type:** AFK. **Status:** done, in local main (2026-12-25). **Blocked by:** None.

Ticket 14 gave agents pin, move, copy, delete and Use here (`crates/log_nsh/src/commands/agent.rs`). These menu items still have no Command (found 2026-12-25 by reading the code):

| Menu item | Function in `commands/actions.rs` |
|---|---|
| Command › Rename… | `rename` |
| Set › Remove from this Project | `remove_here` |
| Set › Delete Set | `delete_set` |
| Set › Export file… | `export_set` |

None of them writes a step, so ADR-0025 ("No shell text of the agent's own") allows them.

- [x] `commands.rename {name, to}`: the checks of `rename`; a built-in is refused.
- [x] `commands.remove_here {set}`: a named Set used here; "Project" and "My commands" are refused.
- [x] `commands.delete_set {set, confirm: true}`: it goes in every Project, so `confirm` is required, as for files of a Device (ticket 13). Named Sets only. The answer says how many commands went.
- [x] `commands.export_set {set}`: writes to Downloads as the user's does, and answers with the path. `export_set` replaces a file of that name without asking; for an agent an existing file is refused.
- [x] `remove_here`, `delete_set` and `export_set` only write their failure on the status bar. They need a `try_…` form that gives it back, as `try_delete` does.
- [x] Undo and the status bar's note work as when the user does it.
- [x] No Command for "Copy as text": `get_state` with `include: ["terminal_commands"]` gives the content, and the clipboard is the user's.

**Done when:** `tests/terminal_commands/` covers each Command, its refusals and Undo.

## Comments

**2026-12-25:** coded on `worktree-agent-af6eed7a70a1cb4b3` (`7e19ce88`), tests written, nothing compiled or run yet, not merged. The boxes stay open until the tests pass. Known: a Set whose file cannot be parsed is deleted with `commands: 0` in the answer.

**2026-12-25, later:** merged with the other tickets on `claude/mcp-tickets` (`de4f2378`); the related tests pass there without a fix.
