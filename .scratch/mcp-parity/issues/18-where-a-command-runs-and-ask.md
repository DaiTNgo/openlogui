# 18: Where a command runs, and whether it asks, stay with the user

**Type:** AFK (was HITL). **Status:** done, in local main (2026-12-25). **Blocked by:** None.

**Decided 2026-12-25 (user):** agents get no Command for any of these. Only the user changes them, in the app.

| What | Where in `commands/actions.rs` | Why |
|---|---|---|
| "Ask before running" | `set_ask` | An agent may not run a command that asks; if it could switch this off, the question would protect nothing. |
| Connection Types | `set_types` | It widens where a line the user wrote for one kind of machine can run. |
| Edit Set…: its Devices | `save_set` | The same. |

A Set's Projects are changed one at a time with `commands.use_here` and `commands.remove_here` (ticket 17).

Known and left as it is: `commands.move` can put a command into a Set with other Devices. The Device's "Agents may use this Device" box holds in any case.

- [x] "Kept from agents by design" in `README.md` names the three.
- [x] Test: no Command takes `ask`, `types` or a Set's Devices for a command or Set that exists. `commands.add_set` takes `devices` for a new, empty Set: that stays.
- [x] Test: `commands.copy` and `commands.move` of a command that asks give one that asks. By the code, copy keeps it (`copy_into`).
- [ ] The three go into the allow-list of ticket 16 when it is made.

## Comments

**2026-12-25:** coded on `worktree-agent-af6eed7a70a1cb4b3` (`cd8bfc05`), tests written, nothing compiled or run yet, not merged. The boxes stay open until the tests pass. The allow-list box waits for ticket 16.

**2026-12-25, later:** merged with the other tickets on `claude/mcp-tickets` (`de4f2378`); the related tests pass there without a fix.
