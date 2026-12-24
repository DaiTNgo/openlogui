# 07: Logs that belong to no span are shown or counted

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** 01.

Three kinds of Log Record are missing from the tab with no word about it:

1. With a trace id, but no span id or one not read: gathered in `TraceTree::logs` (`crates/log_core/src/telemetry/assemble.rs`), never drawn.
2. In a trace with no span: the trace has no summary, so it is not in the list.
3. With no trace id: `put_log` returns before keeping it. A file of only logs then says "No span was read from this Log Space's lines."

- [x] Kind 1: a row "Logs with no span (n)" at the end of the waterfall, made up like the group of spans whose parent was not found, with its marks and its logs in the details.
- [x] Kind 2: the head of the tab says how many traces have only logs.
- [x] Kind 3: the head says how many logs have no trace id. They are not listed here: the Main View has them.
- [x] With logs but no span, the empty state says so ("1,204 log records were read, but no spans"), not that nothing was read.
- [x] `otel.traces` and `otel.spans` give the same counts.

Tests: `log_core` `telemetry_assemble`; `log_nsh` `mcp_otel`.
