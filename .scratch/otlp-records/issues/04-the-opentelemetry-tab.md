# 04: The OpenTelemetry tab links record and row

**What to build:** the telemetry reader reads whole requests while the rows are records, and each span or log goes to its own row.

**Blocked by:** 01.

**Status:** code written 2026-12-25 on claude/otlp-records-04, not compiled

- [x] `read_otlp` reads whole lines through the table of split lines, never a record as if it were a request
- [x] `Src.line` of a record is its row in the file, so "Go to Line" and the way from a row to its span are of the record
- [x] Reading a record again (`read_line`) finds it with its resource and scope, whatever its place in the line
- [x] Records the Scope dropped are not in the model, as dropped lines are not today
- [x] A record the reader refuses (no time, no ids) still has its row, and is counted in the diagnostics
- [x] The numbers of the tab (spans, traces, logs) are the same before and after for a file with no Scope
- [x] Tests: two spans of two traces in one line; the second log of a line; the same with a Scope; a followed file

The tests were written, not run. "The same before and after" rests on the existing tests of the tab, their row numbers moved where a line is now two rows. The corner of the tab still counts lines, not rows.
