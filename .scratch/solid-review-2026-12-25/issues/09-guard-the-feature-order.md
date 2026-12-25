# 09: The guard checks the feature order, not only cycles

**Type:** task

**Status:** needs-triage

**Blocked by:** None

## Problem

`log-nsh-layout/order.md` gives the order of the features; `feature_graph.py` only fails on a cycle. A use against the order passes until a second one closes the loop, and then the wrong commit gets the blame. The first is there: `view/grid/gutter.rs:179` uses `inspector::record_said`, while `inspector` is above `view`. `back_edges.py` reports it, but nothing runs it and it lives in `.scratch/`.

## What to build

- Move `record_said` ("Line 4, record 2 of 7") next to the record numbers it says, in `log_core`; both screens use it.
- Put the order in `scripts/feature_graph.py` and fail on a use against it, with the allowlist as for the other rules. Name the order in ADR 0048 R11.

- [ ] `check_layout.sh` fails on a new use against the order
- [ ] No use against the order is left
