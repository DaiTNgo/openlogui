# 02: A line holding several records finds all of them

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

`LineRanges::insert` (`crates/log_core/src/telemetry/pvec.rs:91`) replaces the record already at a line. For an OTLP line with many spans or logs,
`SrcLookup::lookup` therefore knows only the last one, and pressing that line in the Main View chooses that span, maybe of another trace.

There is a second effect to check: choosing a span moves the Main View to its line. `LinkGuard` stops the echo once; any later move to
the same line would jump to the last record of the line.

- [ ] Failing test first: a line with spans A and B; the line finds both.
- [ ] The lookup keeps every record of a line, in the order read.
- [ ] Main View to tab: if the span now chosen is one of the line's, it stays chosen; else the first record of the line is chosen.
- [ ] `lines_of` still gives the right line count for Chunked Records and Continuation Lines.
- [ ] A file with one record per line costs no more memory than now, or the difference is measured and written here.

Tests: `log_core` `telemetry_assemble` and the unit tests of `pvec.rs`; `log_nsh` `mcp_otel`.
