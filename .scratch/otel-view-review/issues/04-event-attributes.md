# 04: Event attributes in the span details

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

`detail_lines` (`crates/log_nsh/src/otel/traces/detail.rs:83`) shows an event's time offset and name only. For an `exception` event this hides
`exception.type`, `exception.message` and `exception.stacktrace`, which are read already (`Event::attrs`).

- [ ] Each event is followed by its attributes, visibly under it.
- [ ] `exception.stacktrace` keeps its line breaks and is never truncated; pressing it copies all of it.
- [ ] An event with no attributes looks as it does now.
- [ ] Works for events from a Reader Plugin.
- [ ] Looks come from the kit (no private component or hard-coded size).
- [ ] The "Chi tiết span" requirement of `openspec/specs/otel-viewer/spec.md` names event attributes.

Tests: `log_nsh` `mcp_otel` (`otel_tab.rs`).
