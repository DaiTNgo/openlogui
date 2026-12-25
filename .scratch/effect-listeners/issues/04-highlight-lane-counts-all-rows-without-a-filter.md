# 04: Without a Filter, the ruler's Highlight lane counts every row on every batch

Status: done

**Blocked by:** none

## What happens

`view/grid/ruler_lanes.rs:410`: with a rule pinned to the ruler and no Filter, the lane is `count_pinned(p.bytes(), &places, 0..len, n)`: one pass over the paint of every row, on the UI thread, each time `paints` is set, which is every batch. `rebuild-on-change/09` made the case *with* a Filter grow by the batch (`PassHits`) and left this one as it was.

`paced` (same file) draws a lane at most once a second, but its effect reads `steps.get()`, so the memo is worked out at every batch anyway: up to about ten counts a second for one drawing.

The cost grows with the lines held. Measured below.

## Measured

2026-12-25, this Mac, dev build of the tests, `tests/perf/effect_cost.rs`, 1,000,000 lines: `count_pinned` runs **3 times a batch**, 0.31 ms each (worst 0.83), about 1 ms a batch. With 20,000 lines it is 0.012 ms: it grows with the lines, so about 3 ms a run is to be expected at 10 million (not measured). Low for now.

**After** (same probe, 2026-12-25): no full count in any batch (was 3 a batch, 1 ms); a batch reads its own rows and at most 63 more (`PaintHits`, `ruler_redraws.rs`).

## What to build

Either is enough; the first is preferred, as it is the shape the other lanes have:

- Count by the batch without a Filter too: `PassHits` over all rows, or prefix counts kept beside `Paints` and grown with them. Counted afresh when `base`, the pinned rules or the lineage change.
- Or work the steps out only when they will be drawn: `paced` looks at the time before it reads `steps`. The last steps must still show in the end, and a choice of the user must still show at once.

## Done when

- [ ] After N batches the lane equals a full count at several ruler heights (as the `pass_hits_*` tests do).
- [ ] A probe counter (`lane_hit_rows`) says a batch of 1,000 lines on 1M reads about 1,000 rows, not 1M.
- [ ] A new pinned rule, an edited rule and a trim count again from the start.
- [ ] Run: `cargo nextest run --lib ruler` in both crates, `--test perf ruler_redraws`.
