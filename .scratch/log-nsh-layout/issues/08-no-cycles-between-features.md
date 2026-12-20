# 08: R11 — no cycles between features

**Type:** task
**Status:** needs-triage
**Blocked by:** 03
**Related:** ADR 0048 R11 (already added; this ticket builds the check)

## Problem

ADR 0048 lets a feature call another's `pub` actions (R2, R3) but does not forbid A → B → A. Rust allows cycles inside one crate, so slices can grow into one tangle without any error. A feature that spans several areas (Copy View Settings: Filter, Highlight, Search, Columns) has no stated rule for which way the calls go.

## What to build

- R11 in ADR 0048: the graph of feature → feature `use` is acyclic. When two features need each other, the shared part moves down (`ws/` for shared ids/state, `log_core` for logic), or a third feature orchestrates both and neither calls it.
- An orchestrating feature (one that only combines others, e.g. `view/share.rs`) is allowed and named as such in its `mod.rs` doc.
- `scripts/feature_graph.py` (stdlib): reads `use crate::<feature>` per folder, prints the graph, exits non-zero on a cycle; called by the guard (ticket 06). Optional `--dot` output for a picture in `docs/`.
- Record today's cycles after 03 as the first list to break (one sub-ticket each).

- [x] ADR 0048 amended with R11 (2026-12-21)
- [ ] Graph script fails on a cycle and passes on main (or lists the known ones, each with a ticket)
