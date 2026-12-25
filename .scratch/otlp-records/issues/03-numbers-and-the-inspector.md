# 03: Line numbers, and the Inspector shows resource and scope

**What to build:** the user can tell which line a record is of, and read what the line says for all its records.

**Blocked by:** 01.

**Status:** done 2026-12-25 on claude/otlp-records, tests pass; not merged into main

- [x] The Gutter shows the file's line number on the first row shown of a line, nothing on the rows after it. The rows keep their +, click and drag
- [x] When the rows are sorted by time, or a Focus Tab shows some of them, each row whose row above is of another line shows its number
- [x] Lines after a split line have the number `grep -n` gives
- [x] The label of a row's gutter: "Line 12, record 3 of 8"
- [x] The Inspector shows the record, then resource and scope, each once, under a heading; Pretty works on both. For several rows of one line they are not repeated
- [x] Resource and scope are read from the line when the Inspector asks, not kept per row. A line of 8,000 records does not hold up the UI thread
- [x] A Marker is painted on the record's text; resource and scope can be selected and copied, not marked
- [x] Headless tests: numbers with and without a Scope, by time, in a Focus Tab; the Inspector with one and with two rows of a line

Tests are in `crates/log_nsh/tests/views/otlp_records.rs`: they pass. A Marker on the record text needs no change: a row and the Inspector paint the row's own text, which is the record.
