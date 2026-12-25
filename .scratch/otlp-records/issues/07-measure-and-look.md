# 07: Measure, and look at it in the app

**What to build:** proof that it is right and still fast, on files like the user's.

**Blocked by:** 01 to 06.

**Status:** measured and looked at 2026-12-25; open: the user's own file

- [x] An ordinary log of the usual size opens as fast as before, within the noise of three runs
- [x] An OTLP file of the same number of records, once one a line and once 1,000 a line: opening, memory, Search and scrolling are close to each other
- [x] A Search for a service that has every record of the file: time, and the counts and the Overview Ruler with that many Matches
- [x] One line of 10,000 records: scrolling and the Inspector stay smooth
- [x] In the app, light and dark: Main View, Patterns, Inspector, a Bookmark, the OpenTelemetry tab
- [ ] The user's own OTLP file. It has not been tried yet with any of the OTLP work

## Results (2026-12-25)

`crates/log_core/tests/records_measure.rs`, release, best of 5, "before" is `3fa955cf` (a line is a row), the two run in turn.

| File | | Before | After |
|---|---|---|---|
| Ordinary log, 3,000,000 lines, three rounds | open | 192, 146, 166 ms | 162, 154, 156 ms |
| | Search, 200 screens | 7 to 26 ms, 19 ms | the same |
| | memory | 51.3 MB | 51.3 MB |
| 1,000,000 records, one a line | open, two rounds | 422, 398 ms | 415, 434 ms |
| | memory | 18.1 MB | 18.1 MB |
| 1,000,000 records, 1,000 a line | open | 17,359 ms | 288 ms |
| | memory | 0.0 MB (1,000 rows) | 17.2 MB |
| | Search: nothing, 200 rows, every record | 20, 47, 13 ms | 3, 5, 16 ms |
| | 200 screens | 3,459 ms | 15 ms |
| One line of 10,000 records | open; 200 screens | 9 ms; one row | 18 ms; 11 ms |

- `index_source`, on one thread, which Indexing is checked against, reads one record a line 20% slower (1.38 to 1.65 s for 1,000,000), an ordinary log 1.5%. The app does not open files that way.
- In the app a Search for the service of all 1,000,000 records: the counter, the Overview Ruler and the Inspector's painted resource are right, next Match answers in 1 ms. On the line of 10,000 records, going to a row with the Inspector open on Pretty answers in 1 to 5 ms. Scrolling by hand was not tried.
- Looked at in light and dark: Main View, Inspector, Patterns, a Bookmark, the OpenTelemetry tab.
- Found by it and fixed: a `*.jsonl` file opens with the JSON Lines format, and its lines were not split. A line its template does not match is now split.
