# 09: OTLP fields the reader drops

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

`crates/log_core/src/telemetry/otlp.rs` never reads these, so nothing can show them. In order of use:

- [x] `droppedAttributesCount`, `droppedEventsCount`, `droppedLinksCount` of a span, and `droppedAttributesCount` of its events, links and logs: the details say "3 attributes dropped by the SDK", only when above 0. Otherwise the data looks whole when it is not. The spec requires these counts to be kept even in non-OTLP formats (https://opentelemetry.io/docs/specs/otel/common/mapping-to-non-otlp/).
- [x] Scope version of a span, beside its scope name; scope name and version of a log.
- [x] `observedTimeUnixNano` of a log, kept apart when `timeUnixNano` is there too; shown only when the two differ.
- [x] Scope attributes, last: rarely there.

They go in the full records only (`SpanRec`, `LogRec`): the light records and the memory per span do not grow. `otel.spans` gives those of a span too.
What concerns a log shows in the opened log of 06; if 06 is not done yet, read the fields here and leave showing them to 06.

Left out on purpose (2026-12-24): `traceState` (for the tracing systems themselves), `flags` (only "sampled" is defined) and `schemaUrl` (for
schema converters). All are still in the raw line in the Main View. `eventName` is in 11.

Tests: `log_core` `telemetry_otlp`; `log_nsh` `mcp_otel`.
