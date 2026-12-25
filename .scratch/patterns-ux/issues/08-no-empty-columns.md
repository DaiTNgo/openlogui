# 08: No empty columns

**What to build:** a log whose lines have no level or no time gives the room of those columns to the pattern, and one line says why they are missing.

**Blocked by:** 07.

**Status:** ready-for-human

- [x] Check first, and write it here: why the user's OTLP JSON Lines file has neither. Does the record lack `timeUnixNano` and `severityText`, or are they there and not read? If they are not read, that is a bug of its own: open a ticket, do not cover it with the hint

  **Answer (from the code; nothing run):** they are not read into the lines Patterns counts, whatever the record holds. Ticket 10.
  - Patterns counts Entries of the Line Index: level from `Model` table stats (`pattern/scan.rs`, `IndexedFile::read`), time from `Space::row_time` (`pattern/of_space.rs`, `focus/patterns.rs` `compute`), which is also what First, Last and When use.
  - With the "OTLP JSON Lines" format (`%{GREEDY:message}`, `formats/built_ins.rs`) the whole line is the MESSAGE: no time, no level.
  - With Auto-detect (also a `*.jsonl` name: "JSON lines" does not match an OTLP line, so it falls back) `parse_json_log_event` reads top-level keys only (`timestamp`, `time`, `@timestamp`, `datetime`, `date`, `ts`; `level`, `severity`, `loglevel`, `log_level`). An OTLP line has only `resourceLogs` / `resourceSpans` / `resourceMetrics` at the top. Both match the screenshot: the time and level are inside the pattern text.
  - `timeUnixNano`, `observedTimeUnixNano`, `severityNumber`, `severityText` are read by the telemetry reader only (`telemetry/otlp.rs` `log`), into `LogRec` for the OpenTelemetry tab; nothing writes them back to the line.
  - In that reader: a record with only `observedTimeUnixNano` gets it as its time; only `severityNumber` gives a severity with an empty text; a record with neither time is left out with a diagnostic. Trace lines give spans (times, no log level); metrics lines are passed over.

  **Unknown:** what the user's file holds (not available).
- [x] Level is not drawn when no pattern has a level, First and Last when none has a time. The sorts and the level control that need them go too
- [x] The columns do not flicker: during the Scan a column that has appeared stays; whether one is missing is decided when the Scan is done
- [x] The line reads "These lines have no time or level of their own." It names only what is missing
- [x] "Choose log format…" is beside it only when another Log Format of the app would read them from this file; otherwise only the sentence
- [x] The line can be closed, for this Log Space until the app restarts
- [x] New since is not offered when no pattern has a time
- [x] When, and the chart in the details, go by line number then, and say so
- [x] First and Last leave the list while the details are beside it and below 660 pt
- [ ] Headless tests: a log with both, with neither, and with a level only

## Comments

2026-12-24. The mockup shows the button always. For an OTLP file another Log Format may lose the OpenTelemetry tab, so it must not be offered blindly.

2026-12-25. The box "First and Last leave the list while the details are beside it and below 660 pt" moved here from ticket 07.

2026-12-25. Built, not compiled or run (parallel agents: code only). To run: `cargo test` of `log_core` `other_format_reads`, `log_nsh` unit tests `focus::patterns::columns`, then nextest `patterns_columns` (new), `patterns_head`, `patterns_narrow`, `patterns_details`, `patterns_tab`, `text_fits`, `no_own_looks`, `no_literals`. By eye: the line, "When, by line" in its column, and the columns beside the details.

Choices: "has levels / times" is what any counted pattern has had since its table was made. "Choose log format…" reads the first 200 lines and asks for more than half of them to have what is missing; it is never offered for a Log Space with telemetry. The Pattern table is now also made again when the Log Format changes (before, a new format kept the old patterns).

2026-12-25. Merged into `claude/patterns-ux`; the related tests pass there (log_nsh lib and views, log_core pattern). Looked at in the app: the details beside the list, a log with and one without times and levels, light theme only. Boxes still open were not checked.
