# OTLP records: each record is a row of its own

**Goal:** an OTLP JSON line that holds several records shows as several rows, each with its own time, level and MESSAGE, so that Patterns, Filter, Search and the counts are about records.

**Status:** asked for by the user on 2026-12-25 (spec and tickets only). No code changed yet.

## Problem today

One line of such a file is one request of many records (the Collector batches them). Today a line is one row:

- MESSAGE is one record's; a chip `+N` says how many are left out.
- The time is the earliest record's while the text is the heaviest record's, so the two may not belong together.
- Patterns counts one record a line, and an ERROR hides the INFO records beside it.
- A Filter, a Bookmark, a Marker or a Match is of the whole line.

## What the user sees

- A log record, a span or a metric is a row: time, level and MESSAGE by the rules of `telemetry-mapping` for one record. No earliest time, no highest level, no `+N`.
- The rows of a line are in the order of the line. By time, and merged with other files, they sort as any row does.
- **The text of a row is its record** (`{"timeUnixNano":…,"body":…}`), exactly as written. That is what a copy and an export give, and what a Marker is painted on.
- **Search reads the record, its resource and its scope.** A Match in the resource counts for every record under it, so a Search for `service.name` finds what it finds today. Such a row may have nothing painted in it: the Inspector shows the Match.
- The Gutter shows the line's number in the file on the first row of the line that is shown; the rows after it have none. Its label, the Inspector and a Bookmark export say "Line 12, record 3 of 8".
- The Inspector shows the record, and under it, once, what the line says for all its records: resource and scope.
- The OpenTelemetry tab goes to the row of the record, not to the line.
- A Scope that hides INFO drops the INFO records and keeps the ERROR ones of the same line.

**Not split:** a line of one record (its row stays the whole line, as today); a line with no records; a line that is not whole JSON; a file read by a Reader Plugin; a line the template of its Log Format matches (one it does not match is read by Auto-detect, so it is split: a `*.jsonl` file opens with JSON Lines). These read as they do now.

## How

**A row is a stretch of the file.** The Line Index keeps the length of each row and expects rows to follow each other. A record's row takes the bytes from its start to the start of the next record of the line; the text ends at the end of its JSON object. This is what the index does already for lines the Scope dropped: their bytes count to the row before, and `line_text` leaves them out.

- The head of the line (`{"resourceLogs":[{"resource":…`) counts to the row before it, or moves the start when it is the first of the file. Same for a dropped record.
- `LineMeta.flags` gets a bit, "a record of an OTLP line". Readers that turn bytes into text ask it whether to end at the line break or at the end of the object.
- A sparse table beside `SkipTable` has one entry per split line: its first row, where the line starts, its length, its number of records. It gives the line's number of a row, "record 3 of 8", and the whole line for the Inspector and the telemetry reader. A file with no split line holds nothing.
- Reading a row reads its record only. A line of thousands of records is parsed once, at Indexing.

**Cost.** Each record costs what a line costs (`LineMeta` 16 bytes, its length, its Filter values). A file of 10,000 lines of 1,000 records is 10 million rows: memory follows records, not lines. Ticket 07 measures it.

## Traps found in the code

| Where | What breaks |
|---|---|
| `parser/text.rs` | A record with no time would become a Continuation Line of the record above. A record never is one: it takes the latest time, as a line whose time cannot be read |
| `IndexedFile::extend` | A last line without a line break is read again when it grows: today one row is popped. All rows of that line must go, and the row before gives back the head's bytes |
| `IndexedFile::without_first`, live limits | A cut inside a line leaves records with no start. Cut at the first row of a line, or read again |
| `index/scan.rs` `FileTexts`, `split_lines` | Splits by line break, not by length |
| `LineTest::block` | Finds candidates in the raw bytes; the test of the row must end at the object, or the next head gives false Matches. With 06, a candidate in a head is one for all the rows under it |
| `Space::in_time_order` | True for any space of one file. Records of one line are often out of order (one stretch per resource), so finding a time by halves would miss |
| `otel/reader.rs` | Reads rows as whole requests, both at first and when a record is read again for its details |
| `Space::file_numbered`, `numbering` | Count one row a line apart from skips |
| Bookmarks kept with a Log Space | Kept as (file, row in the file): after the change the same number is another record |

## Decisions

- **Split in the index, not in the view.** Everything after it (merge, Filter, Search, Patterns, Bookmarks, agents) works on rows and needs no notion of records.
- **Rejected: write a file with a line per record** and open that. Nothing else would change, but the file is on disk twice with its resource repeated for each record, line numbers and copies are not the file's, and a followed file needs a second pipeline.
- **Rejected: rows that open and close under their line.** Patterns, Filter and Search would still be about lines.
- **Rejected: every row holds the whole line** and says which record it is. A Search for one record's text would match all records of the line, also those under another resource, and each row read would parse the whole line.
- **No setting.** The old reading has no use of its own once the Inspector shows resource and scope.
- An ADR records this in ticket 01 (next free number; 0054 is taken).

## Decided by the user

2026-12-25: **Search also finds the text of the resource**, and a Match there counts for every record under it. Asked for with the cost known: one word can match thousands of rows. The scope follows the same rule, so nothing a Search finds today in it is lost (not asked; say so if it should be otherwise).

Left out: `service.name` as a Filterable Column. It was offered in place of this and is not needed for it; it can be a change of its own.

## Tickets

| | | Blocked by |
|---|---|---|
| 01 | A line of several records is indexed as rows | |
| 02 | A followed OTLP file keeps its rows right | 01 |
| 03 | Line numbers, and the Inspector shows resource and scope | 01 |
| 04 | The OpenTelemetry tab links record and row | 01 |
| 05 | Bookmarks, copies and agents know records; `+N` goes | 01, 03 |
| 06 | Search finds a record by its resource | 01, 03 |
| 07 | Measure, and look at it in the app | 01 to 06 |

01 to 06 go into main together: with 01 alone the OpenTelemetry tab reads records as broken requests, and a Search loses the resource.
