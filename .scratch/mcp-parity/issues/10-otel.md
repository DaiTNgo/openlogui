# 10: OpenTelemetry tab

**Type:** AFK. **Status:** done but for the box left open, in local main (2026-12-25). **Blocked by:** None.

Only `otel.show_traces` exists and it returns nothing.

- [x] Read: `otel.traces {filter?, sort?, limit}` (trace id, root span, service, start, duration, span count, error) and `otel.spans {trace}` (span id, parent, name, service, start, duration, attributes) from the otel.rs Model (otel_tab.rs:89/:222).
- [x] `otel.go_to_line {trace|span}` (otel_tab.rs:1272/:1444/:1467).
- [x] `otel.filter {text}`, `otel.sort {…}`, `otel.clear` (:986/:1050/:998) for the user's tab.
- [x] Read plugin diagnostics (:55/:1017).
- [ ] `otel.set_reader {reader}` (:1497) — goes with 12's reader choice.

## Comments

**2026-12-25:** Already there (`otel/cmds.rs`): `otel.traces`, `otel.spans`, `otel.diagnostics`, `otel.go_to_line`, `otel.filter`, `otel.sort`, `otel.clear`. Nothing added. `otel.set_reader` is not made, and nothing is left to do for it: the reader belongs to the Log Format, and `log_format.set_reader` (ticket 12) sets it.
