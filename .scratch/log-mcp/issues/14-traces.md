# 14: OpenTelemetry traces in log_mcp

**Type:** HITL (is it wanted?). **Status:** needs-triage. **Blocked by:** 04.

The MCP Server in the app gives traces and their spans (`otel.traces`, `otel.spans`, `crates/log_nsh/src/otel/cmds.rs`). `log_mcp` has nothing for them. Opening `logs/otel-demo.jsonl` with the binary built on 2026-12-25 00:02 gave the Log Format "JSON lines" and two columns, `resourceLogs` and `resourceSpans`, holding raw JSON. Later commits changed how OTLP lines are read, so look again first.

## Suggested

- One tool, `traces`: without `trace`, the list (id, root span, service, start, duration, spans, errors) with `filter`, `errors_only`, `sort` and `limit`; with `trace`, its spans as an indented table.
- Text tables as `read` gives, not the app's JSON.
- The assembling is already in `log_core::telemetry` (`Assembler`, `TraceSummary`). What drives it is in `log_nsh/src/otel/` and would have to move down first, as a pure move (ADR-0048).

## To decide

- [ ] Is it wanted here, or is the app the place for traces?
- [ ] A ninth tool does not fit the 6,000 characters (see README): raise the limit in ADR-0051, or show the tool only when an OTLP file can be read.
- [ ] Order against `.scratch/otlp-records/`, which changes what a row of an OTLP file is.
