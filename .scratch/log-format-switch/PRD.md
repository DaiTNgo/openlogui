# Changing the Log Format shows at once

Review of 2026-12-24, by reading the code; nothing was run or measured for it. User report: a picked Log Format does not show right away, the app is "computing something".

**What it computes.** A pick indexes every line again: the time, level and module of each line, then the rows' order, counts and ruler. That work is needed (Filter, Search, ruler and order use it). Waiting for all of it before drawing the ~50 lines on screen is not: `IndexedFile::entry` parses a row's text when it is drawn.

**What the rules say.** `CONTEXT.md` rule 42 (Reading Never Blocks) names "another Log Format": in the background, results show as they come. ADR-0022 accepts that every file is read again, not that the view waits for it.

| Case | What happens now | Ticket |
| --- | --- | --- |
| Static Log Space | Read off the UI thread, but the old columns and the old name in the chip stay until every file is indexed | 01 |
| Live Log Space | Lines held are indexed and the space built on the UI thread: the window freezes | 02 |
| Two picks in a row | Both reads run to the end; the older pick can end up shown | 03 |
| Same format picked, or a file's own while the whole Log Space shows | Everything is read again and nothing changes | 04 |
| Going back to the format before | Indexed again: the Index Cache keeps one format per file | 05 |

**Known number** (`nsh-smooth-scroll/06`, release, 107 MB, 1.01M lines): Indexing 1.19 s with a Log Format, 0.10 s with Auto-detect, 8 ms from the Index Cache. It does not include merging and counting.

Order: 03 and 04 are small; 01 is what the user reported on files, 02 on Live.
