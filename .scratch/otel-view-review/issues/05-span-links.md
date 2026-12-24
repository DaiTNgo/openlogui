# 05: Span links in the span details

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

The OTLP reader fills `SpanRec::links`, and `otel.spans` gives them to an agent, but the span details never show them.
Links are how a consumer span points at the producer's trace.

- [ ] A "Links (n)" part lists each link's trace id, span id and attributes; absent when there is none.
- [ ] Pressing a link to a trace in the Log Space opens that trace with that span chosen (`show_span` in `traces/link.rs`).
- [ ] A link to a trace not read says so and only copies its ids.

Not here: links from Reader Plugins. The WIT contract has none (`wit/logapp-telemetry-0.1.0.wit`), so `to_model.rs` gives an empty list; adding them is a
new contract version.

Tests: `log_nsh` `mcp_otel`.
