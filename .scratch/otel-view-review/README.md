# OpenTelemetry Traces tab: what it shows and what it hides (review 2026-12-24)

Method: read `crates/log_nsh/src/otel/`, `crates/log_core/src/telemetry/`, the plugin conversion and `openspec/specs/otel-viewer/spec.md`.
Code reading only: the app was not run, no test was run, no code was changed. Line numbers are of 2026-12-24.

| # | Ticket | Kind | Blocked by |
|---|---|---|---|
| 01 | Each log of a batched OTLP line shows its own body | bug | - |
| 02 | A line holding several records finds all of them | bug | - |
| 03 | The trace filter finds child spans | bug (spec not met) | - |
| 04 | Event attributes in the span details | gap | - |
| 05 | Span links in the span details | gap | - |
| 06 | Severity, attributes and resource of a span's logs | gap | 01 |
| 07 | Logs that belong to no span are shown or counted | gap | 01 |
| 08 | Duration, service, date and long keys are readable | gap | - |
| 09 | OTLP fields the reader drops | gap | - |
| 10 | Metrics | needs a decision | - |
| 11 | Logs without a body are kept, and named by their event name | bug | - |

Suggested order: 01, 02, 11, then 04, 06, 07, then the rest. 04, 05, 06, 08, 09 and 11 all edit `otel/traces/detail.rs`: do them one after another.

The OpenTelemetry spec does not say what a viewer must show; what to show was chosen by its use when debugging. Not shown on purpose: `traceState`, `flags`, `schemaUrl` (see 09).

Already fine: records dropped for a missing field are counted in the diagnostics; `otel.spans` gives an agent the links and the event attributes.
