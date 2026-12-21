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

2026-12-21 (layout-c18, nothing compiled): moved
- `view/ruler.rs` to `log_core/src/ruler.rs` (pure counting; shim `pub use` left at the old path). `filter/compute.rs`, `search/scan.rs` now use `log_core::ruler`.
- `delta::card_span` to `Space::card_span` (`spaces/timeline/mod.rs`; `Space` cannot go to `log_core`); `marks/actions.rs`, `marks/markdown.rs` call it. `delta::card_span` is a shim.
- `grid::tests::space_of` to `spaces/test_support.rs` (cfg test); `focus/tabs.rs`, `search/scan.rs` tests use it; shim in `grid::tests`.
- `columns::{strip, guide_line, HANDLE_W}` to `kit/resize.rs` (pure builders); `otel/traces/mod.rs` uses them; shim in `columns`.
- `share::items`: `highlight::panel::{section_menu, rule_menu}` take the View Settings items as a parameter; `shell/right_dock.rs` (the caller) passes `view::share::items(..)`.

Left, with reason:
- `focus/tabs.rs` uses `grid::{row_list, frame, vbar_over, Cache, ...}`, `columns::{track_scroll, Pane}`, `bar::{QueryField, query_field}`: these read `Ws` signals, so they cannot go to `kit` (R1) nor `log_core`. Needs a decision: either `focus/` Focus Tab body becomes a `view/` screen embedded by shell, or `grid` row list/frame moves to `ws/` as a closed-list item.
- `filter|focus|highlight|marks|search/cmds.rs` use `view::cmds as vc` (`agent`, `both` helpers and the shared command bodies): not in this ticket's site list; the helpers belong to `palette::Command` builders.

### 2026-12-21 re-scope

The "intended direction" and "Fix" above are replaced by `../order.md` (fixed order, allowed and forbidden moves, scope by source folder). No new code in `ws/`, no hooks.
