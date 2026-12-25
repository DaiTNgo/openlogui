# 01: A line of several records is indexed as rows

**What to build:** Indexing gives one row for each log record, span or metric of an OTLP line that has at least two. The row's text is its record. See "How" in `../PRD.md`.

**Blocked by:** None (can start immediately).

**Status:** done 2026-12-25 on branch claude/otlp-records, not merged: 01 to 06 go into main together

- [x] `parser/otlp_line.rs` gives the records of a line with their byte ranges, in the order of the line, in one parse. It reads one record alone too (its kind known), by the same rules for time, level and message
- [x] Rows follow each other in `LineIndex`: the head of the line and dropped records count to the row before, as `LineIndex::skip` does
- [x] `LineMeta.flags` marks a record's row; one function turns the bytes of a row into its text, and every reader uses it: `read_lines`, `Block::read`, `raw_lines`, `scan_raw`, `scan_selected_raw`, `LineTest::block`, `FileTexts`
- [x] The end of a record is found with strings and escapes in mind (`"body":"}"`)
- [x] The table of split lines: row to line number, "n of m", and the byte range of the whole line. Empty for a file with none
- [x] A record is never a Continuation Line, and its lines above are no Parent Line. With no time it takes the latest time
- [x] The Scope judges each record. `SkipTable` counts a line as dropped only when all its records are
- [x] Same condition as today for reading OTLP: Auto-detect, or the shipped "OTLP JSON Lines" format. Never with a Reader Plugin
- [x] A one-file space whose rows are not in time order says so in `in_time_order`, so Go to Time and the Time Range are right
- [x] The table is in the Index Cache; `INDEX_CACHE_VERSION` goes up
- [x] `index_source` and the parallel Indexing give the same index, whatever the block size
- [x] Tests: logs of two resources and two scopes; spans; metrics; one record; no records; cut JSON; `\r\n`; no last line break; a Scope that drops the first, a middle, the last and every record; the text of a row has nothing of the head or of the next record (06 adds the resource to Search); an ordinary log gives the index it gave before
- [x] `openspec/specs/telemetry-mapping/spec.md`: the rules for several records of a line go, one row per record comes
- [x] The ADR, and `CONTEXT.md`: a word for a row that is a record (check it against Chunked Record and Log Record)
