# 18: break feature edges into `view`

**Type:** task
**Status:** needs-triage
**Blocked by:** 09
**Related:** 08, ADR 0048 R1, R11, R12; `scripts/feature_graph.py`, `feature-graph.dot`

## Problem

Ticket 08's cycle list. Intended direction (high to low): `palette, mcp, settings, view, spaces, bottom, inspector, compare, search, focus, marks, live, terminal, commands, devices, files, diagnostics, filter, highlight, formats, otel, kit`. The edges below go against it and keep the 22-folder cycle alive.

`view` (grid, ruler, columns, share) is a high folder, but lower ones use its building blocks: `grid::{FrameIds, Gutter, ListKind, row_list, frame, look_key}`, `columns::{strip, guide_line, track_scroll, HANDLE_W}`, `ruler::{count_pinned, count_levels, count_by_prefix}`, `delta::card_span`, `share::items`. `search` and `filter` use them in tests only (`grid::tests::space_of`, `ruler::*` in benches).

## Sites (file, item :lines)

#### `filter` → `view`
- `filter/compute.rs` — `ruler::count_pinned` :867,872; `ruler::LENS_STRETCHES` :872; `ruler::count_levels` :877

#### `focus` → `view`
- `focus/tabs.rs` — `grid::{FrameIds, Gutter, ListKind}` :38; `columns::track_scroll` :1040; `columns::Pane` :1040,1058; `grid::look_key` :1041; `grid::row_list` :1045; `grid::frame` :1056; `grid::vbar_over` :1065; `bar::QueryField` :1147; `bar::query_field` :1163; `grid::{Cache, KEPT, block_of, with_row_near}` :1199; `grid::tests` :1225,1253

#### `highlight` → `view`
- `highlight/panel.rs` — `share::items` :619,628

#### `marks` → `view`
- `marks/actions.rs` — `delta::card_span` :261
- `marks/markdown.rs` — `delta::card_span` :63

#### `otel` → `view`
- `otel/traces.rs` — `columns::HANDLE_W` :293; `columns::strip` :374; `columns::guide_line` :397

#### `search` → `view`
- `search/scan.rs` — `grid::tests` :236; `ruler::count_by_prefix` :272


## Fix (R11)

- `grid`, `columns`, `ruler` are generic row and column widgets and counting: to `kit` (widgets) and `log_core` (`ruler` counting, no UI), per ticket 02's rule. `delta::card_span` is a pure fn on `Space` rows: `log_core`.
- `share::items(w, Part)` is the Copy View Settings menu (the example in ticket 08): `view/share.rs` stays an orchestrating feature (R11 allows it) and `highlight/panel.rs` gets the menu through a slot, or `view` asks `highlight::items()` (higher calls lower).
- Test helpers (`grid::tests::space_of`) to a `test_support` module in `log_core`.

## Acceptance

- [ ] No `use crate::view` left in `filter/`, `focus/`, `highlight/`, `marks/`, `otel/`, `search/` (`python3 scripts/feature_graph.py` lists no such edge)
- [ ] The `cycle:` line in `scripts/layout_allowlist.txt` loses these members or is deleted when the last sub-ticket lands
- [ ] Tests of the touched features pass (related tests only)

## Comments
