# 10: OpenTelemetry tab

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

Only `otel.show_traces` exists and it returns nothing.

- [ ] Read: `otel.traces {filter?, sort?, limit}` (trace id, root span, service, start, duration, span count, error) and `otel.spans {trace}` (span id, parent, name, service, start, duration, attributes) from the otel.rs Model (otel_tab.rs:89/:222).
- [ ] `otel.go_to_line {trace|span}` (otel_tab.rs:1272/:1444/:1467).
- [ ] `otel.filter {text}`, `otel.sort {…}`, `otel.clear` (:986/:1050/:998) for the user's tab.
- [ ] Read plugin diagnostics (:55/:1017).
- [ ] `otel.set_reader {reader}` (:1497) — goes with 12's reader choice.
