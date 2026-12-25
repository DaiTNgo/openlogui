# 06: Search finds a record by its resource

**What to build:** a Search for text of the resource or the scope finds every record under it, as it finds the whole line today.

**Blocked by:** 01, 03.

**Status:** ready-for-agent

- [ ] The table of split lines (01) also has the runs of records under one resource and scope, and where their text is in the file
- [ ] A Search is tested on the record, its resource and its scope together: in `checkout && declined` one word may be in the resource and the other in the record. A phrase or a regex never matches across two of them
- [ ] Only the resource and scope a record is under count, not those of other records of the line. The names around them (`resourceLogs`, `scopeLogs`) are in none
- [ ] Text of a resource is tested once per Search, not once per record. A Search that no resource matches costs what it costs with 01 alone, within noise
- [ ] The same rule wherever a Search text is tested: the Search, a Focus Tab made from it, find in a Focus Tab, the rows and Matches given to agents (`scan_rows_with`, `scan_listed`), log_mcp
- [ ] Not changed: Highlight Rules, Markers and "contains" in the Filter and the Scope read what they read of a row today
- [ ] The Inspector paints the Matches in resource and scope too, so a row with nothing painted in it shows why it was found
- [ ] An agent is told: a row found only by its resource says so in place of an empty list of Matches
- [ ] Tests: two services in one line, a Search for one finds its records only; the `&&` above; a word in both counts a row once; a Scope that drops the first record of a resource; a line of one record as before
- [ ] `openspec/specs/log-search/spec.md` and `telemetry-mapping/spec.md` say the rule
