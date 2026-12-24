# 06: Severity, attributes and resource of a span's logs

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** 01.

In the span details a log is its offset and body on one truncated line. Its severity is seen only as a red mark on the waterfall (ERROR and up), and
its attributes nowhere in the tab.

As important as 04: OpenTelemetry's newer guidance (Development) is to record an exception as a log, not as a span event
(https://opentelemetry.io/docs/specs/semconv/general/recording-errors/), so the stacktrace is then in a log's attributes.

- [ ] Each log shows its severity, in the level colors the Main View uses (INFO neutral). Use `severity_text` when given, else the name of the number's range.
- [ ] A log can be opened in place to read its whole body and its attributes; pressing it still goes to its line.
- [ ] `exception.stacktrace` is shown as in 04: line breaks kept, never truncated, copied whole.
- [ ] An opened log shows its resource only where it differs from the span's.
- [ ] Bodies and attributes are read only for rows in sight: today `detail_lines` reads every log of the span again at once.

Tests: `log_nsh` `mcp_otel`.
