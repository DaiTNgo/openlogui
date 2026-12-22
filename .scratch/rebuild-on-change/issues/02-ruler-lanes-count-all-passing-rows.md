# 02: Ruler lanes and level totals recount every passing row per batch while a Filter is on

Status: needs-triage

crates/log_nsh/src/view/grid/ruler_lanes.rs: `level_totals` (~45), the `level` computed (~88), `highlight`, `matches` read `w.file` / `stats`. Every Live batch sets both. With no Filter the lane uses `space.level_stretches(n)` (per-pixel, cheap). **With a Filter** it runs `count_levels((0..rows.len())...)` over all passing rows: O(passing rows) per batch, on the UI thread. Filter-heavy Live spaces (a Filter on a busy MODULE) pay this several times a second.

`marker_rows` (~57) also rebuilds and sorts all Markers of the space on each `w.file` change, though only `w.marks.kept` and the space key matter: read `f.key()` through its own `computed` so a batch that keeps the key does not wake it (the `computed` re-runs on any `w.file` write, only its output is compared).

**Do:** make the Filter case incremental like the build: keep the per-stretch counts and add only the rows that appended (the stretches change when the row count does, so keep counts per fixed bucket and merge). Give `marker_rows`, `level_totals` a key-only dependency.
**Done when:** with a Filter on, batch time on the ruler does not grow with passing rows; test compares incremental lanes with a full count.
