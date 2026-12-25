# 14: Terminal Command editing

**Type:** AFK. **Status:** done on a branch, not tested (2026-12-25). **Blocked by:** None.

Agents run `terminal./name` but cannot see or change a Command's steps, Sets, pins.

Decided 2026-12-21 (user): agents read definitions and organize (pin, move to Set, copy, delete, Use here, new Set) but never create or edit steps: `commands.new` / editing steps over MCP are refused with USER_ONLY (ADR-0025 "No shell text of the agent's own").


- [x] Read: Command Sets, each Command's steps, Set, Devices, `ask` (commands/model.rs) — `include: ["terminal_commands"]`.
- [x] Read: output of runs the user made from the Commands tab (commands/tab.rs, commands/run.rs), last N per Command.
- [x] `commands.pin`, `commands.move {to_set}`, `commands.copy`, `commands.delete`, `commands.use_here {set}`, `commands.new_set` (commands/tab.rs:995–:1006, dock.rs:291/:421–:437/:501).
- [x] Creating or editing steps refused in gate.rs with USER_ONLY (check `commands.new`, `commands.import` too: importing a .toml writes steps); a test sees to it.

## Comments

2026-12-25: all of it was already in the code (`commands/agent.rs`, `agent_gate::STEP_COMMANDS`). "New Set" is `commands.add_set`. Of runs, the app keeps only the last one per Command, so `last_run` gives that one, its last 100 lines. Added to the HTTP test `mcp_agent_group::an_agent_edits_log_formats_and_reads_the_lists_it_picks_from`: a Command's steps are read, `commands.new` and `commands.import` are refused.
