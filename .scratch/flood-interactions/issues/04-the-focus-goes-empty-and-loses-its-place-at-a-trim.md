# 04: At a trim the Focus is empty for a moment and loses its place

Status: done on branch `claude/flood-interactions` (2026-12-25), not merged

**Blocked by:** none; `rebuild-on-change/13` step c would remove the first half

## What happens

- **Flicker:** with a Filter, the Focus shows no rows for a moment after a trim. LEVEL = ERROR at 5,000/s, window 30,000: empty in 15 of 188 looks over 8 s (6 of 177 in another run). At 1,000/s, window 30,000: 7 looks in 20 s. Not seen at 5,000/s with the default window of 100,000 (0 looks over 5 trims).
- **Place lost:** scrolled up 20 rows, the Focus shows other lines at the first trim. At 1,000/s, window 30,000, it was then at the newest lines and went on with them (123 changes of the top line in 20 s). At 5,000/s, window 100,000, it moved about 20,000 lines at each trim.

## Why (read in the code)

A trim gives the build a new lineage, so the Filter tests every row again and the Focus has no rows until it answers. The Main View's list has row keys (`key_at`, `view/grid/list.rs`); the Focus's list returns before that and has none, so nothing holds its place.

## Do

1. Keep the Focus's last rows on screen until the Filter's new answer is there, mapped by `row_key`; drop those that left.
2. Give the Focus's list the same keys and, as 02, put its top line back.

## Done when

`flood_panels` and `flood_focus_reading`: never empty, and the top line stays unless it left the Live Window.

## Done

At a trim the lines listed, shown, found and selected in the Focus are renumbered at once (`Fp::rows_trimmed`), and its list has row keys.

Measured after: `flood_panels` 5,000/s w30,000: empty in 0 of 150 looks. `flood_focus_reading` 1,000/s w30,000 and 5,000/s w100,000: empty 0, the top line changed 0 times. Tests: `live_trim::the_focus_of_a_filter_stays_over_trims`, `..._of_a_search_...` (fail on the code before).
