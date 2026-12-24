# 03: The trace filter finds child spans

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

The box says "Filter — trace id, span name or service" and the spec asks for the same, but `ListFilter::keeps`
(`crates/log_nsh/src/otel/snapshot.rs:44`) looks only at the root span's name and service. A trace that calls `payment` below its root is not found.

- [ ] Text matches the name or service of any span of the trace; trace id prefix and "Errors only" work as now.
- [ ] The match runs on the Assembler thread, never the UI thread. Names are interned: match the names once, then look for traces using them.
- [ ] The Commands `otel.traces` and `otel.filter` match the same way, and their argument texts say so.
- [ ] The count reads "3 of 120 traces" while filtered (the spec asks for shown over total; today only the shown count is there).
- [ ] Time to filter is measured on a trace file of about 1 million spans and written here.

Tests: `log_nsh` `mcp_otel`.
