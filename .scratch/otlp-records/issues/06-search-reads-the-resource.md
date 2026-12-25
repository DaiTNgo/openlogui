# 06: Search finds a record by its resource

**What to build:** a Search for text of the resource or the scope finds every record under it, as it finds the whole line today.

**Blocked by:** 01, 03.

**Status:** code written 2026-12-25 on claude/otlp-records-06, not compiled

Tests are in `index/records_tests.rs`: written, not run. The Index Cache fixture for version 6 is still to be written (`LOG_CORE_WRITE_INDEX_CACHE_FIXTURE=1`).

- [x] The table of split lines (01) also has the runs of records under one resource and scope, and where their text is in the file
- [x] A Search is tested on the record, its resource and its scope together: in `checkout && declined` one word may be in the resource and the other in the record. A phrase or a regex never matches across two of them
- [x] Only the resource and scope a record is under count, not those of other records of the line. The names around them (`resourceLogs`, `scopeLogs`) are in none
- [ ] Text of a resource is tested once per Search, not once per record. A Search that no resource matches costs what it costs with 01 alone, within noise
  - Tested once for each distinct text in each block of rows a scan reads, not once in the whole Search. Open: cost not measured (ticket 07).
- [x] The same rule wherever a Search text is tested: the Search, a Focus Tab made from it, find in a Focus Tab, the rows and Matches given to agents (`scan_rows_with`, `scan_listed`), log_mcp
- [x] Not changed: Highlight Rules, Markers and "contains" in the Filter and the Scope read what they read of a row today
- [ ] The Inspector paints the Matches in resource and scope too, so a row with nothing painted in it shows why it was found
  - Open: another ticket builds the Inspector's resource and scope part. It can paint with `Compiled::ranges` on each of the two texts.
- [x] An agent is told: a row found only by its resource says so in place of an empty list of Matches
  - `search_rows` and log_mcp `search`; `read_rows` with `searched` does not say it.
- [x] Tests: two services in one line, a Search for one finds its records only; the `&&` above; a word in both counts a row once; a Scope that drops the first record of a resource; a line of one record as before
- [x] `openspec/specs/log-search/spec.md` and `telemetry-mapping/spec.md` say the rule
