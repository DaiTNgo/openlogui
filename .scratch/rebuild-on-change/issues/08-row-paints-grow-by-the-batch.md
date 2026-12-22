# 08: Row paints grow by the batch

**What to build:** With Highlight Rules in force and Live lines coming in, the paint of each row is worked out for the new rows only, when 06 says "grown from N". A change of rules, Log Space or lineage paints all rows as now.

**Blocked by:** 06 (can run beside 07)

**Status:** done

- [x] After N batches, the paints equal what painting all rows gives (test compares both), including a Continuation Line whose first line came in an earlier batch.
- [x] Turning a rule on or off, or changing it, paints all rows.
- [x] With no rule in force nothing is worked out, as now.

## Comments

Check first whether a Continuation Line takes its paint from its Parent Line; if it does, the new rows must see the old paints.

2026-12-23, branch `claude/rebuild-08-paint-759c0b`. Checked first: a Continuation Line takes its column values from its Parent Line, which is the nearest row ABOVE it (`ParentCursor::parent_of`); an Expr rule reads only the row's own text; no rule reads across lines. So a new row cannot change an old row's paint, and nothing has to be repainted from a Parent Line's row: the new rows only need to see the old rows (they do, `with_rows` gives all rows). That holds as long as `Grown` means the old rows did not change (06's lineage).
Done: `highlight/paint.rs` `paint_from(rules, rows, idx: Option<..>, from, cancel)` (bytes of rows `from..`; `paint` = from 0); new `highlight/grow.rs`: `kept(prev, space, from, colors, ids)` gives the last paints only if they cover exactly `from` rows of this Log Space with the same rules' colors and ids, `paint_grown` appends the new rows' bytes to them. The paint effect in `view/filter_run.rs` asks `paint_done.answer`: `Grown{from}` + `kept` -> paint from `from`; `Again`, or kept not matching -> paint all as before. `Paints` keeps its shape (`rows: Arc<Vec<u8>>`). No rule in force: nothing is worked out, as before. Rule on/off/changed -> `Again{Rules}` -> all rows.
Tests (no GUI, `grow::tests`): N batches (one per row, uneven edges) == one full paint, with a stack trace whose ERROR first line is in an earlier batch than its Continuation Lines; the non-vacuous paint bytes are asserted; `kept` refuses another Log Space / row count / rule color / rule id; fewer rows paints all; a stopped run gives nothing.
Ran from `crates/log_nsh`: `cargo nextest run --lib highlight::grow` (6 pass); probe `cargo nextest run --features testing --test perf --run-ignored all --no-capture batch_cost_time` once (Time order, 1M lines): run counts per 8 batches unchanged, as expected (one paint run per batch, 8 started/8 committed in Filter + Highlight and Highlight on; stream 34 paint runs for 87 batches), batch median 41-48 ms as before (05: 43-45 ms; the time measures when the count shows the rows, the paint runs off the UI thread, so it does not show). What changed is the rows each run paints (all ~1.1M before, the ~1,000 new ones now); the probe counts runs, not rows, so that number is not measured here. Not run: Received/File probes, full suite, GUI.
