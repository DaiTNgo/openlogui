# 09: Highlight lane of the ruler counts by the batch

**What to build:** With a Filter on, the Highlight lane of the overview ruler adds only the new passing rows to what it already counted, as the Level lane does (`PassLevels`, ticket 02), instead of reading the paint of every passing row on each batch. The lane looks the same as before.

**Blocked by:** 07, 08

**Status:** done

- [x] After N batches the lane's steps equal a full count at several ruler heights (test compares both).
- [x] A change of Filter, rules, time range or lineage counts again from the start.
- [x] With no Filter the lane works as now.

## Comments

2026-12-23, branch `claude/rebuild-09-lane-f63229` (merged main in first: 07/08 were not in the base).

`log_core::ruler::PassHits` (model: `PassLevels`): keeps the passing rows a pinned rule painted, sorted; `extend` reads only the passing rows after those counted when the set grew at its end (else false, count afresh); a row whose paint is not worked out yet (`hit` None) and rows from `total` on wait for a later call; `stretches` = binary searches. `Paints` got `base`: the `seq` of the paint of all rows a chain of grown paints started from (grown paints keep it, a full paint starts a new one), so the lane can tell "grown" from "repainted with the same colors and ids" (a rule's expression edited). `view/grid/ruler_lanes.rs` `with_pass_hits` (cache per Log Space, 4 kept, thread-local): reused while key, lineage, Filter, `base` and pinned places are equal; afresh on a relative/any Time Range or a set not grown; same Filter-change race handling as `with_pass_levels`. No Filter: `count_pinned` as before.
Ran: from `crates/log_core` `cargo nextest run --lib ruler::` (21 pass, incl. new `pass_hits_*`: N batches == full count at 1/8/37/180/1024 stretches, refusal of fewer rows / moved last row, waiting for unpainted rows and rows past total); from `crates/log_nsh` `cargo nextest run --lib ruler highlight::grow filter::compute` (21 pass, incl. `a_filter_limits_the_highlight_lane_to_its_rows`); `scripts/check_layout.sh`. Not run: GUI, probe, full suite. `with_pass_hits` itself (the cache wiring) has no test of its own.
