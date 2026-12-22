# 14: Terminal Command editing

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

Agents run `terminal./name` but cannot see or change a Command's steps, Sets, pins.

Decided 2026-12-21 (user): agents read definitions and organize (pin, move to Set, copy, delete, Use here, new Set) but never create or edit steps: `commands.new` / editing steps over MCP are refused with USER_ONLY (ADR-0025 "No shell text of the agent's own").


- [ ] Read: Command Sets, each Command's steps, Set, Devices, `ask` (commands/model.rs) — `include: ["terminal_commands"]`.
- [ ] Read: output of runs the user made from the Commands tab (commands/tab.rs, commands/run.rs), last N per Command.
- [ ] `commands.pin`, `commands.move {to_set}`, `commands.copy`, `commands.delete`, `commands.use_here {set}`, `commands.new_set` (commands/tab.rs:995–:1006, dock.rs:291/:421–:437/:501).
- [ ] Creating or editing steps refused in gate.rs with USER_ONLY (check `commands.new`, `commands.import` too: importing a .toml writes steps); a test sees to it.
