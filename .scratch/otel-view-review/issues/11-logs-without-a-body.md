# 11: Logs without a body are kept, and named by their event name

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

In the OpenTelemetry logs data model `Body` is optional, and a record with a non-empty `EventName` is an Event
(https://opentelemetry.io/docs/specs/otel/logs/data-model/). The OTLP reader (`Reader::log` in `crates/log_core/src/telemetry/otlp.rs`) counts a missing body
as an error and drops the record, so an event with only `eventName` and attributes is lost from the tab. `eventName` is never read.

- [ ] Failing test first: a log with `eventName` and attributes and no `body` is kept, with no diagnostic.
- [ ] A log with neither body nor event name is kept too.
- [ ] `LogRec` has the event name: the `eventName` field, else the deprecated `event.name` attribute.
- [x] Where a log's body shows (span details, the label of a waterfall mark), a log without one shows its event name, else "(no body)".
- [x] A log with both shows both in the details.
- [ ] A log with no time is still an error.
- [ ] `openspec/specs/telemetry-mapping/spec.md` line 7 says a Log Record needs "time và body", so the code follows our spec and our spec is stricter than OpenTelemetry's. Change it: only time is needed.
- [ ] The comment on `ReadOut::check` (`telemetry/model.rs`), which leaves the body to the reader to check, says the same.

Not here: event names from Reader Plugins; the WIT contract has no field for one.

Tests: `log_core` `telemetry_otlp`; `log_nsh` `mcp_otel`.
