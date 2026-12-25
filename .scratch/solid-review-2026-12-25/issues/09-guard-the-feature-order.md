# 09: The guard checks the feature order, not only cycles

**Type:** task

**Status:** code done worktree-agent-aec74735c09e2f57b, tests not run

**Blocked by:** None

## Problem

`log-nsh-layout/order.md` gives the order of the features; `feature_graph.py` only fails on a cycle. A use against the order passes until a second one closes the loop, and then the wrong commit gets the blame. The first is there: `view/grid/gutter.rs:179` uses `inspector::record_said`, while `inspector` is above `view`. `back_edges.py` reports it, but nothing runs it and it lives in `.scratch/`.

## What to build

- Move `record_said` ("Line 4, record 2 of 7") next to the record numbers it says, in `log_core`; both screens use it.
- Put the order in `scripts/feature_graph.py` and fail on a use against it, with the allowlist as for the other rules. Name the order in ADR 0048 R11.

- [x] `check_layout.sh` fails on a new use against the order
- [x] No use against the order is left

## Done (2026-12-25)

`record_said` is `log_core::index::records::record_said`. `ORDER` in `scripts/feature_graph.py` is the one list (`back_edges.py` reads it, R11 names it); a feature folder with no place in it fails too, and `scripts/new_feature.sh` says so. Proved by a use of `inspector` in `view/grid/gutter.rs` and an unlisted folder: both fail, both taken out. Tests to run: `a_record_row_is_called_by_its_line_and_its_place_in_it` (`log_core`), `otlp_records` (`log_nsh`, `views`).
