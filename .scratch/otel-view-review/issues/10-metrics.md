# 10: Metrics

**Type:** HITL. **Status:** needs-triage. **Blocked by:** None.

`resourceMetrics` lines are recognised and passed over (`crates/log_core/src/telemetry/otlp.rs:73`). ADR-0035 left metrics for a later change, and ADR-0041 has the
receiver answer them as rejected. A file of only metrics opens the Traces tab with "No span was read from this Log Space's lines."

To decide:

- Are metrics wanted in a log viewer at all, or only named as not shown?
- If wanted: a tab of their own, which kinds first (gauge, sum, histogram), and whether the receiver then takes them. That is an OpenSpec change, not one ticket.

Small step that holds either way:

- [ ] The tab says how many metric lines it passed over, in the head and in the empty state.
