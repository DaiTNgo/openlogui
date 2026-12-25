# 10: An OTLP line's time and severity do not reach the line

**What to build:** a line of an OTLP JSON Lines file has the time and level of its log records, so the Main View, the Filter, the Time Range and Patterns (Level, First, Last, When) can use them.

**Blocked by:** none.

**Status:** done 2026-12-25, in local main (0c87d333)

- [x] Say which time and level a line with several records takes (one line is one request), and a line of spans or metrics
- [x] `timeUnixNano`, else `observedTimeUnixNano`, is the line's time
- [x] `severityText`, else `severityNumber`, is the line's level
- [x] Patterns of such a file have Level, First and Last
- [x] Headless tests: a log record with both, with `severityNumber` only, with `observedTimeUnixNano` only; a trace line; a metrics line

## Comments

2026-12-25. Found while doing ticket 08 (see its first box). Read from the code, not run: the built-in "OTLP JSON Lines" format is `%{GREEDY:message}`, and Auto-detect reads only top-level JSON keys, so neither gives an OTLP line a time or a level. Only the telemetry reader (`log_core/src/telemetry/otlp.rs`) reads them, for the OpenTelemetry tab. What a Pattern of such lines should say (the whole JSON today, not the record's body) is a related choice.

2026-12-25. Done: `log_core/src/parser/otlp_line.rs`, used by Auto-detect; the built-in "OTLP JSON Lines" format reads by Auto-detect while its template is the shipped one. A line with several records takes the earliest time and the highest level; spans give their start, metrics their data points' time, neither a level. Index Cache version 3. Seen in the app with a made-up file (light theme), not with the user's own.

Left as they are: the TIMESTAMP cell shows the nanoseconds as the line has them (what a cell shows is always a stretch of the line); a Pattern is still of the whole JSON, not of the record's body; the preview of the Log Format editor shows the shipped format with MESSAGE only. Seen on the way, not fixed: in the Patterns details a long template with no spaces runs under the ×.

2026-12-25, asked for by the user: MESSAGE, and so the Pattern, is the record's body (else its event name), not the whole JSON; a span's or a metric's name for those lines. Of several records, the first of the highest level: the others are not in the MESSAGE cell, only in the line (Search, Inspector, OpenTelemetry tab). The body is shown as written, so a line break in it reads `\n`.

Seen in the app with a made-up file of 4,000 lines (light theme): six patterns, each a short sentence with its level. Seen on the way: in the chosen row of the list "1 of 758" ran over the When chart.

Both overlaps fixed on this branch: "1 of n" is in the row only while the details are closed, with its own room before the chart; a long word with no spaces wraps in the details in place of running under ×. Tests in `tests/views/patterns_columns.rs`; seen in the app (light theme).

2026-12-25, asked for by the user, in local main too: the TIMESTAMP cell of an OTLP line shows the date in UTC (`2025-12-16 15:46:40.380Z`) in place of the nanoseconds, so Go to Time reads it too. The stored line, Search and the Inspector keep the number. `INDEX_CACHE_VERSION` 4 (the column's width is in the cache).

2026-12-25, on `claude/otlp-patterns-fixes`, three things the user saw left:
- A line of several records shows `+N` before its MESSAGE (agents: `more_records`). Its time is still the earliest record's and Patterns still counts one record a line.
- A long value with no spaces wraps in the details and in the card of a chip.
- Beside the details, When is drawn whole or not at all: the details have the chart of the chosen pattern.
