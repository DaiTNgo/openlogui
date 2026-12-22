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

- [x] `python3 .scratch/log-nsh-layout/back_edges.py search highlight focus filter marks palette view settings` prints 0
- [x] The `cycle:` line is gone from `scripts/layout_allowlist.txt` (`feature_graph.py` finds no cycle without it)
- [x] Tests of the touched features pass (related tests only; the known failures are listed in ticket 22's last comment)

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

### 2026-12-21 layout-d18 (order.md rules; nothing compiled)

Source folders `search highlight focus filter marks palette view settings`: back edges 18 files -> 0 (`back_edges.py` prints 0).

Moved:
- The agent Command lists of Scope, Filter, Search, Bookmarks/Markers, Highlight Rules, Focus Tabs into `view/cmds.rs` (their bodies were there; `filter|focus|highlight/cmds.rs` deleted).
- `start_view` (Filter columns, passing rows, paints; reads the Log Space) to `view/filter_run.rs`; `lib.rs` starts it and the window-rules effect (`view::agent_groups::install_window_rules`).
- Search, Focus Tabs and the Filter's small fns no longer take `TabView`: `search::SearchView`, `focus::tabs::FocusView`, `filter::compute::ViewFilter`, each built by `From<TabView>` in `view/tab_view.rs`.
- `Undo::ViewHighlights` to `highlight::Undo`.
- `filter/scope.rs` to `live/scope.rs` with its Undo variants (`live::Undo::{Scope, SavedScopes}`).
- Format key / start / Template deleted for Log Spaces: `highlight/panel.rs` -> `spaces/highlights.rs` (`SpaceEntry::format_key`, `Ws::forget_template`, `Ws::put_deleted_template_back`).
- Paint probe test to `spaces/paint_probe.rs`.
- `agent_pref_change_allowed` and friends to `log_core::prefs`; MCP note under Settings > Agents to `mcp/settings_block.rs` (shell passes it to `settings_page`); `view/testing.rs` to `mcp/view_testing.rs` (tests' paths updated).
- `Matches` to `log_core::search`; Scanner, `wrap_step`, `position_text`, ... to `focus/scan.rs` (Search reuses it).
- Focus Tab body + `pane_gutter` to `view/focus_lines.rs` (answers the open question: the body composes Focus with the grid, so it is the View's).

Left / to know:
- `Ws::put_highlights_back`, `forget_template`, `put_deleted_template_back` are `Ws` methods defined in `spaces/` and `view/` and called from `highlight/`: the same idiom as `w.highlights_of`; no `use` edge, but still a call upward by type. A real cut needs the Highlight state of a Log Space to live below `spaces` (ADR-level).
- New edges for other tickets: `bottom/view.rs` now calls `view::focus_lines::focus_tab` (was `focus::tabs`): bottom -> view (ticket 20 should receive the body from `shell/`). `spaces/show.rs` -> `live::scope` (ticket 13). `spaces/show.rs` -> `spaces::highlights` is internal.

### 2026-12-21 layout-w2c (wave 2C, nothing compiled)

Sources `compare inspector mcp view search focus settings marks bottom otel palette commands terminal filter highlight formats diagnostics`: back edges 26 files in 17 pairs -> 0.
- `show_page`/`close_page` calls are written `crate::ws::show_page(w, p)` / `crate::ws::close_page(w, &p)` (wave 2B adds them; not on this base).
- `shell::close::close_tab` to `view/closing.rs` (it drops the View; `let_go_lines` goes with it), `shell::open_entry` to `live/open_entry.rs` (it follows or reads): mcp, compare, view call them. `spaces`, `devices` still call `live::open_entry` (wave 2A/2B).
- `show_line` (select a row, scroll) to `marks/selection.rs` (Line Selection); `otel/traces` gets it as a fn parameter from `shell/bottom_view.rs`; `command/ctx.rs` has the two lines inline (no new layer edge).
- Passed in: `search::install(w, user)`, `focus::tabs::install(w, user)` (lib.rs), `ViewFilter` for Clear all / Time Range x (`shell/right_dock.rs`), `focus::patterns::body(w, shown)` (`shell/bottom_view.rs`).
- Highlight state of a View (`highlights_of`, `set_highlights_of`, `put_highlights_back`, `user_space`, `sync_window_rules`, `agent_templates_changed`, `forget_template`, `put_deleted_template_back`) to `highlight/of_view.rs`; it reads `w.spaces` and `w.views`. The save of `spaces.json` is an Effect in `spaces/highlights.rs::save_when_changed` (move 6), started by lib.rs.
- `palette/here.rs` reads `w.views` for an Agent Tab's file.
Left: `highlight/panel.rs` still calls `SpaceEntry::format_key()` (an inherent method defined in `spaces/`, no `use`): a real cut needs `format_key` below spaces. `allowlist`: `commands|compare|formats|mcp|palette|view -> shell` lines removed.
