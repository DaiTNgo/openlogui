# 21: The Focus, the ruler and Bookmarks start over when rows are merged

Status: needs-triage

Found by reading the code (2026-12-23), after 14. In Row Order Time a batch with late lines merges them into the end of the rows: the Space gets a new `lineage()`, and `Space::rows_shared_with(old)` says how many first rows stand. The Filter, the paints, Matches and the row cache go on from there. These still start over on every such batch, about 6 times a second with two files:

| What | Where |
|---|---|
| The Focus's lines, and Find's hits among them | `focus/tabs.rs` `work_out` (the run before is used only for the same lineage), `publish` (a new chain, so Find scans every listed line again) |
| The ruler's Level and Highlight counts | `view/grid/ruler_lanes.rs` `LevelsCache`, `HitsCache` |
| Bookmarks and Breaks | `live/anchors.rs`, `live_space/found_rows.rs` `BreakRows::place`: every line is looked for again from row 0 |

**The Level lane in Time with a Filter** (measured in 10 / PRD: made about 13 times a second for a handful of Views). When the new build lands, the passing rows are still those of the old one, so `with_pass_levels` reads old row numbers against new rows: it counts errors that do not pass, or none, and the lane goes blank and back, which `paced` lets through at once.

**Do:**
1. Focus: keep the lines below the shared rows, work again from the trace that crosses that place, and scan only from there for Find.
2. Ruler: do not count the rows of one build against another (keep what is shown until the pass of this build lands); cut the counts at the shared rows, then extend.
3. Bookmarks and Breaks: marks on rows below the shared ones keep their rows; the others are looked for only from there on.

`None` from `rows_shared_with` starts over, as before.

**Done when:** random late batches give the same Focus lines, Find hits, lane counts, Bookmark rows and Break rows as working from scratch; a test-only count shows the work per batch does not grow with the rows held; the Level lane never shows an error the Filter hides.
