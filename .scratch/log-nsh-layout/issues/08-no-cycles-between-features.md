# 08: R11 — no cycles between features

**Type:** task
**Status:** resolved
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
- [x] Graph script fails on a cycle and passes on main (or lists the known ones, each with a ticket)

## Comments

`scripts/feature_graph.py` built (`--dot` for Graphviz; maps `use … as` shim names from `lib.rs`). First run after ticket 03: ONE cycle, 22 folders big (bottom, commands, compare, devices, diagnostics, files, filter, focus, formats, highlight, inspector, kit, live, marks, mcp, otel, palette, search, settings, spaces, terminal, view), recorded as a known cycle in `scripts/layout_allowlist.txt`. R1 breaks: `kit` imports `files`; `ws` imports 19 features (ticket 05: `ws/state.rs` still holds their signals). Still to do: one sub-ticket per edge to break; the graph is dense (e.g. `palette` imports 15 folders, `view` 14), so start from the largest feature-to-feature pairs that go both ways. Re-run after ticket 04 rewrites `use` paths: the graph then reads real folder names.

2026-12-21, cycle list: the cycle is cut by 81 feature-to-feature edges against an intended order (`palette, mcp, settings, view, spaces, bottom, inspector, compare, search, focus, marks, live, terminal, commands, devices, files, diagnostics, filter, highlight, formats, otel, kit`; `ws` is ticket 05, `shell` ticket 21). Picture: `feature-graph.dot`. Grouped by target feature into 10 sub-tickets: 12 palette (17 folders; the command vocabulary moves down), 13 spaces (14), 14 settings (9), 15 mcp (8), 16 bottom (6), 17 live (6), 18 view (6), 19 files (3, incl. `kit`), 20 eleven single-item pairs, 21 `mcp`/`palette` import `shell`. Each lists the sites and the R11 fix. This ticket's deliverable (script + list) is done; the breaks are those tickets.
