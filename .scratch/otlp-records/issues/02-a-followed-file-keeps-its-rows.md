# 02: A followed OTLP file keeps its rows right

**What to build:** a Live file of OTLP lines gains and loses whole lines, however many rows each has.

**Blocked by:** 01.

**Status:** done 2026-12-25 on branch claude/otlp-records, not merged: 01 to 06 go into main together

- [x] `extend`: a last line read without its line break and read again takes away all its rows, and the row before it gets its own length back
- [x] A line still being written is not JSON yet: it waits for its line break as today, and is never shown in pieces
- [x] `without_first` and the limits of the Live Window cut at the first row of a line; where they cannot, the file is read again
- [x] Load more puts the rows of older lines above, and the line in view stays where it is (`Space::row_key`)
- [x] Received order keeps the rows of a line together in the order `row-order` gives a tick
- [x] A batch larger than the window's limit of lines is said, not shown empty
- [x] Tests for each, with a line of three records at the cut, and one with a Scope that drops records

**As built:**

- The Live Window counts rows and lets go of whole lines. The newest line stays whole even when it has more records than the window; the Break above says older lines are left, as for any trim. No other words were added.
- Received order: a tick is sorted by each record's own time, as `row-order` says, so records of two files may alternate. Nothing holds the records of a line together when their times say otherwise.
- "New lines waiting" while Paused still counts lines, not records.
- A Log Format change that splits or joins lines gives every row of the file a new place. Bookmarks on those rows are no longer found: for ticket 05.

**Seen, not of this change (read in the code, not reproduced):** `RemoteFileSource` never takes the lines the Live Window let go out of `mem.loaded`, and goes on above the oldest line *it* read. After a trim, Load more may read nothing, or leave out the lines between. Files of many records trim sooner, so they would meet it sooner.
