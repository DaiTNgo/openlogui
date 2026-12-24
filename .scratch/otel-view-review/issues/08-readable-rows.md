# 08: Duration, service, date and long keys are readable

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

- [ ] Waterfall rows: the span's duration is written by its bar, inside the lane at every width (`traces/waterfall.rs`).
- [ ] Waterfall rows: the service can be read, not only told by color. There are 7 colors, so two services may share one, and color alone fails WCAG 1.4.1.
- [ ] Details: an attribute key longer than its 110 px column (`http.response.status_code`) can be read whole. Today it is cut, with no hint.
- [ ] Details: "start" has its date and says UTC.
- [ ] Trace list: the time says UTC, and has a date when the traces are of more than one day.
- [ ] A trace opened folded (over 10,000 rows, from depth 3) says so once, with a way to open all.
- [ ] No layout shift on hover or when a span is chosen; texts fit at the narrowest widths.

Tests: `log_nsh` `mcp_otel`, and the unit tests of `traces/keys.rs`.
