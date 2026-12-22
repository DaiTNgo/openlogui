# 02: Ruler lanes and level totals recount every passing row per batch while a Filter is on

Status: done

crates/log_nsh/src/view/grid/ruler_lanes.rs: `level_totals` (~45), the `level` computed (~88), `highlight`, `matches` read `w.file` / `stats`. Every Live batch sets both. With no Filter the lane uses `space.level_stretches(n)` (per-pixel, cheap). **With a Filter** it runs `count_levels((0..rows.len())...)` over all passing rows: O(passing rows) per batch, on the UI thread. Filter-heavy Live spaces (a Filter on a busy MODULE) pay this several times a second.

`marker_rows` (~57) also rebuilds and sorts all Markers of the space on each `w.file` change, though only `w.marks.kept` and the space key matter: read `f.key()` through its own `computed` so a batch that keeps the key does not wake it (the `computed` re-runs on any `w.file` write, only its output is compared).

**Do:** make the Filter case incremental like the build: keep the per-stretch counts and add only the rows that appended (the stretches change when the row count does, so keep counts per fixed bucket and merge). Give `marker_rows`, `level_totals` a key-only dependency.
**Done when:** with a Filter on, batch time on the ruler does not grow with passing rows; test compares incremental lanes with a full count.

## Comments

2026-12-22 (session rebuild-02-ruler, code only, committed on branch `claude/rebuild-02-ruler-c81fe0`):

- `view/ruler.rs`: new `PassLevels` keeps the passing *error rows* and *warn rows* (sorted), so a count over any number of stretches is binary searches (`count_by_prefix`), exact, not per fixed bucket. `extend` reads only the passing rows after those counted, when the set grew at its end (same length or longer, last counted row still in place).
- `view/grid/ruler_lanes.rs`: `with_pass_levels` keeps one `PassLevels` per Log Space (4 kept, thread-local), reused while key, lineage and Filter are equal; counts afresh with a relative Time Range, or when the set is not the grown one. The Level lane and `level_totals` use it. A Filter change that races its new rows is handled (`filter: None` until a new set arrives).
- `marker_rows` reads the space key through its own `computed`, so a batch that keeps the key does not wake it. `level_totals` cannot be key-only with a Filter (its answer changes with the passing rows each batch); it is now O(new passing rows). The Highlight lane with a Filter (`rows.get(i)` per passing row) is **not** changed: it needs the paint bytes per row and was left for a follow-up.
- Remaining per-batch cost: the Filter itself is evaluated over all rows every batch (`filter/compute.rs`), not in this ticket.
- **Not run** (AGENTS.md: no cargo): the new tests in `view/ruler.rs` (`pass_levels_*`: incremental vs `count_levels`, refusing a changed set, rows past the total). Nothing compiled either, so a build error is possible.
