# 02: A followed OTLP file keeps its rows right

**What to build:** a Live file of OTLP lines gains and loses whole lines, however many rows each has.

**Blocked by:** 01.

**Status:** ready-for-agent

- [ ] `extend`: a last line read without its line break and read again takes away all its rows, and the row before it gets its own length back
- [ ] A line still being written is not JSON yet: it waits for its line break as today, and is never shown in pieces
- [ ] `without_first` and the limits of the Live Window cut at the first row of a line; where they cannot, the file is read again
- [ ] Load more puts the rows of older lines above, and the line in view stays where it is (`Space::row_key`)
- [ ] Received order keeps the rows of a line together in the order `row-order` gives a tick
- [ ] A batch larger than the window's limit of lines is said, not shown empty
- [ ] Tests for each, with a line of three records at the cut, and one with a Scope that drops records
