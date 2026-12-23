# 07: columns and text output in the app's MCP Server

**Type:** AFK. **Status:** done (2026-12-23). **Blocked by:** 02.

`read_rows` and `search_rows` (`crates/log_nsh/src/mcp/rows.rs`) give every cell of every row. Let the agent choose, with the output of 02. Independent of whether 04 passes.

- [ ] `read_rows` and `search_rows` take `columns`, `format` (`json` or `text`), `fold` and `max_chars`.
- [ ] With none of them given, the answer is what it is today, so agents set up now keep working.
- [ ] `decor` with `text` is refused with a clear error: it is structured data.
- [ ] `filtered`, `searched` and `focus_tab` work with the new arguments; `passing`, `matches`, `total`, `len` and `notice` are still given.
- [ ] The descriptions say in one sentence that `text` with few columns costs least, and get shorter overall, not longer.
- [ ] `openspec/specs/mcp-server` is updated.

**Done when:** `tests/mcp_otel/mcp_rows.rs` covers the defaults unchanged, chosen columns, text, `fold`, `max_chars` and the refusal.

Not here: filtering by column inside the call. In the app that is an Agent Tab's Filter (ADR-0025).
