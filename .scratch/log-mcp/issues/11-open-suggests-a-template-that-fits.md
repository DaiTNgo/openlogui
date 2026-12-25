# 11: open suggests a template that fits the file

**Type:** AFK. **Status:** done, in local main (2026-12-25). **Blocked by:** None.

When no Log Format fits, `open` always suggests the same template, with the module in brackets (`crates/log_mcp/src/logs.rs`, "No Log Format fits").

`logs/big-1m.log` has lines like `2026-12-24 00:00:00.083 INFO  api.gateway      GET /v1/cart 200 in 80ms`: no brackets. Auto-detect reads time and level but no module, so `where` on `module` is refused, `count` by module gives "(no module)", and `patterns` puts the module into the message. With `%{TIMESTAMP:timestamp} %{LEVEL:level} %{NOTSPACE:module} %{GREEDY:message}` all 100 sampled lines are read and all of this works. The agent has to work that out itself.

## What to do

- [x] `open` tries a short fixed list of common layouts on the lines it samples (`check_template` does the reading) and suggests the best one, saying how many of the sampled lines it reads.
- [x] A suggestion only: the log stays read by Auto-detect. A first word taken for a module without being one ("Connected to …") must not become a column unasked.
- [x] A column that would have a different value on nearly every sampled line is not suggested as module.
- [x] When none fits, today's text stays.
- [x] The answer says that `module` is missing, so the agent knows before it filters by it.

**Done when:** `tests/stdio.rs` covers a bare module, a module in brackets, lines with no module, and lines nothing fits; opening again with the suggested template gives the module column.

## Comments

**2026-12-25:** coded on `worktree-agent-a6918636edf9065a8` (`d7e114a9`), tests written, nothing compiled or run yet, not merged. The boxes stay open until the tests pass. Known limit: first words that repeat ("Connected") can still be suggested as modules; the answer names them so the agent can judge.

**2026-12-25, later:** merged with the other tickets on `claude/mcp-tickets` (`de4f2378`); the related tests pass there without a fix. Tried on `logs/big-1m.log` too.
