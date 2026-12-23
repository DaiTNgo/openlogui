# 21: The Focus, the ruler and Bookmarks start over when rows are merged

Status: done; related tests pass on `claude/integ-rebuild-13-20`, 2026-12-23; numbers in `../PRD.md`. Left: the ruler's hover tooltip (`view/ruler_lens.rs`) still reads the pass of the old build for a moment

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

## Comments

2026-12-23, branch `claude/rebuild-21-shared-31c92d`. Written only (parallel-session rule): nothing compiled, tested or measured.

### Done

- **Focus** (`focus/tabs.rs`): a merge keeps the lines up to the head of the last trace that starts below the shared rows (`cut_traced`); the same cut applies at the first row where the rows that pass differ (`agree_below`), so Matches of Search that land late cost their tail, not all rows. A run under way is not stopped by a merge; its lines are kept to build on and not shown. Find keeps its hits above the cut (`Listed::cut`) and a scan under way goes on. A pass of another build is waited for (`Passing::stale`).
- **Ruler** (`ruler_lanes.rs`, `log_core::ruler`): while the passing rows (or, for Highlight, the paints) are of an older build, the lanes and the level totals keep what was counted; after, the counts are cut at the shared rows and extended.
- **Bookmarks and Breaks** (`anchors.rs`, `found_rows.rs`): marks above the shared rows keep their rows; the others are looked for from there on. File View Bookmarks are anchored as before.
- Outside these files: `view/filter_run.rs` (the pass says its lineage; grown paints keep their `base` where rows merged; the paint's lineage is noted), `filter/compute.rs` (`Passing::of_lineage` / `stale`, `painted` / `paint_lineage`), a doc line in `highlight/paint.rs`, one call in `live/pump.rs`.

### Left

- As before this ticket: the Focus does not wait for Search after a merge, so for a moment it can list, below the shared rows, lines by the old Matches' numbers. `Matches` does not say its lineage.
- `view/ruler_lens.rs` (the hover over the ruler) still reads the passing rows without looking at their lineage.
- Still per batch in all rows, on a worker: the set intersections and the copy of the lines kept.
- Not covered by a test: the Focus's run scheduling and Find's effect; the Highlight lane's wait.

### To run

- `log_core`: `cargo nextest run -p log_core ruler:: found_rows`.
- `log_nsh`: `cargo nextest run --lib list_tests find_tests`; `--test perf ruler_late_lines ruler_redraws live_batch_ui_work`; `focus_pane`, `bottom_view`, `agent_tab_views`, `live_keep_place`, the tests of Bookmarks and Breaks while Live.

### To measure

`../rate_cost_probe.rs`, Time, one file 300 ms behind, with Filter INFO and with Search `api`: CPU against the table in the PRD; Level lane builds per second with a Filter (was about 13); the ms of `take_in` with 100 Bookmarks and Breaks at 500k lines.
