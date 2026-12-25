# 10: An OTLP line's time and severity do not reach the line

**What to build:** a line of an OTLP JSON Lines file has the time and level of its log records, so the Main View, the Filter, the Time Range and Patterns (Level, First, Last, When) can use them.

**Blocked by:** none.

**Status:** needs-triage

- [ ] Say which time and level a line with several records takes (one line is one request), and a line of spans or metrics
- [ ] `timeUnixNano`, else `observedTimeUnixNano`, is the line's time
- [ ] `severityText`, else `severityNumber`, is the line's level
- [ ] Patterns of such a file have Level, First and Last
- [ ] Headless tests: a log record with both, with `severityNumber` only, with `observedTimeUnixNano` only; a trace line; a metrics line

## Comments

2026-12-25. Found while doing ticket 08 (see its first box). Read from the code, not run: the built-in "OTLP JSON Lines" format is `%{GREEDY:message}`, and Auto-detect reads only top-level JSON keys, so neither gives an OTLP line a time or a level. Only the telemetry reader (`log_core/src/telemetry/otlp.rs`) reads them, for the OpenTelemetry tab. What a Pattern of such lines should say (the whole JSON today, not the record's body) is a related choice.
