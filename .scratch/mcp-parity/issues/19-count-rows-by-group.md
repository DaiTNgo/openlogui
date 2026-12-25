# 19: Count rows by level, module or time

**Type:** AFK. **Status:** done, in local main (2026-12-25). **Blocked by:** `.scratch/log-mcp/issues/10` (the same table, fixed there first).

`log_mcp` has `count`: rows by up to two of level, module, source, a field or a stretch of time, as a small table. The MCP Server in the app has no such thing: `search_rows` gives only a `total`, `patterns.list` groups by message. To learn which module fails, or when errors began, an agent reads the rows or asks once for each value.

- [x] A Command that only reads, `rows.count {by?, query?, regex?, filtered?, limit?}`, on `target`. A Command and not a tool, by the rule in `README.md`; so it needs Allow control, as `patterns.list` does.
- [x] The counting is `log_core::row_count::Counter`. What `log_mcp/src/query.rs` (`count`) does around it (reading rows in runs, Continuation Lines left out) moves to `log_core` if both need it, not copied.
- [x] Kept rows only, as `read_rows`. `filtered` as there: the rows passing that View's Filter and Time Range.
- [x] It runs off the UI thread, stops after 30 s or when the client goes, as `search_rows` does.
- [x] A Live Log Space is counted as it is at the call; the answer says how many rows that was.
- [x] `INSTRUCTIONS` names it among the Commands that only read.

**Done when:** a test in `tests/mcp_otel/` covers level by module, a stretch of time, `filtered` and a query, and the numbers equal those of `log_mcp` on the same file.

## Comments

**2026-12-25:** coded on `worktree-agent-a900e066144e390f0` (`a3998fac`), tests written, nothing compiled or run yet, not merged. The boxes stay open until the tests pass. `rows.count` in `view/count_rows.rs`. Commands got `Ctx::while_waited()`, so work whose answer nobody waits for any more can stop.

**2026-12-25, later:** merged with the other tickets on `claude/mcp-tickets` (`de4f2378`); the related tests pass there without a fix.
