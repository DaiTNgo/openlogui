# 0055. A Record Of An OTLP Line Is A Row

## Context

A line of an OTLP JSON file is a whole request: often several log records, spans or metrics. As one row it took the time of one record, the level of another and the text of a third, and Patterns, Filter and the counts were about requests, not about what happened. Everything in the app works on rows, and a row was a line of the file.

## Decision

Indexing makes a row of each record of an OTLP line that holds at least two (a **Record Row**). It has the time, level and MESSAGE of its record, and its text is the record exactly as the file has it.

- **A row is a stretch of the file.** Its bytes go from the record to the next record of the line; its text ends where its JSON does (`index::records::row_text`). Nothing is copied and no file is written.
- **The bytes between records count to the row above**, as lines the Scope dropped do. Rows follow each other in the Line Index as before.
- **`LineMeta` says a row is a record, and of which kind**, so it is read again without its line. A table with one entry for each split line gives the line's number, which record of how many, and where the whole line is.
- **A Record Row stands alone.** With no time it is no Continuation Line; it takes the latest time. The Scope judges each record.
- **A line keeps one row** when it holds one record or none, when it is not whole JSON, and when a Reader Plugin or a changed template reads the file: those are given lines.

## Rejected

- **A file with a line for each record**, opened in place of the user's: on disk twice, with line numbers and copies that are not the file's, and a second pipeline for a followed file.
- **Rows that open and close under their line**: Patterns, Filter and Search would still be about lines.
- **Every row holds its whole line**: a Search would match records it is not about, and each row read would parse the line.

## Consequences

- A row is no longer a line: rows of a line share its number. What takes a place in the rows for a line of the file must ask the index (`FileIndex::file_line`).
- Memory follows records, not lines: a record costs what a line costs.
- The records of a line are often out of time order (a stretch for each resource), so a space of one such file is searched from the top by Go to Time, not by halves.
- A Live file counts two things. Its text, its source and its Arrival Times count lines; what is held, Breaks, the Live Window and a row's place count rows (`LiveFile::held_lines`, `held`). The Live Window lets go of whole lines, and never of the newest.
- A Live file holds a line whole even when the Scope keeps some of its records only. Which ones is written down as the line comes (`index::kept_records`), so an index built again has the same rows.
- A Log Format with a template makes other rows of the same lines: every row of a Live file then gets a new place, so none is taken for another.
