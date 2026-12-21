# 16: break feature edges into `bottom`

**Type:** task
**Status:** resolved
**Blocked by:** 09
**Related:** 08, ADR 0048 R1, R11, R12; `scripts/feature_graph.py`, `feature-graph.dot`

## Problem

Ticket 08's cycle list. Intended direction (high to low): `palette, mcp, settings, view, spaces, bottom, inspector, compare, search, focus, marks, live, terminal, commands, devices, files, diagnostics, filter, highlight, formats, otel, kit`. The edges below go against it and keep the 22-folder cycle alive.

`bottom` is the Bottom View host. Six folders use its tab vocabulary and layout helpers: `FpTab`, `in_sight(w, tab)`, `open_on(w, tab)`, `dock_w`, `dock_splitter`.

## Sites (file, item :lines)

#### `devices` → `bottom`
- `devices/files/mod.rs` — `dock_w` :103; `dock_splitter` :112

#### `focus` → `bottom`
- `focus/patterns.rs` — `in_sight` :383,396,803; `FpTab::Patterns` :383,396; `FpTab::Focus` :803,804; `open_on` :804
- `focus/tabs.rs` — `in_sight` :267,556,559; `toggle` :447; `open_on` :448,560,637; `slot` :685; `is_open` :787; `place_items` :809

#### `inspector` → `bottom`
- `inspector/mod.rs` — `in_sight` :254

#### `marks` → `bottom`
- `marks/bookmarks.rs` — `FpTab` :12; `open_on` :589
- `marks/markers.rs` — `open_on` :409
- `marks/selection.rs` — `open_on` :110
- `marks/state.rs` — `FpTab` :33

#### `otel` → `bottom`
- `otel/traces.rs` — `in_sight` :439,452; `FpTab::Otel` :439,452

#### `search` → `bottom`
- `search/history.rs` — `in_sight` :215; `open_on` :216


## Fix (R11)

- `FpTab` (tab ids) and `in_sight`/`open_on` (a tab is shown / open it) to `ws/bottom.rs` as ids and signals (R11: `ws` for shared ids and state). `bottom/` implements the opening by observing the signal; features only write the "open this tab" request.
- `dock_w`, `dock_splitter` (devices/files panel): layout widgets for any dock: to `kit` as a docked-splitter widget, parameterised by a width signal.
- `marks/state.rs` does `pub use crate::bottom::FpTab`: re-exports via `ws` once moved (also an R1 breach, a `state.rs` must not import a feature).

## Acceptance

- [ ] No `use crate::bottom` left in `devices/`, `focus/`, `inspector/`, `marks/`, `otel/`, `search/` (`python3 scripts/feature_graph.py` lists no such edge)
- [ ] The `cycle:` line in `scripts/layout_allowlist.txt` loses these members or is deleted when the last sub-ticket lands
- [ ] Tests of the touched features pass (related tests only)

## Comments

2026-12-21 (agent, no cargo run): `FpTab` moved to `ws/bottom.rs` (re-exported from `ws`; `bottom::FpTab` and `marks::FpTab` kept/dropped: `bottom::layout` keeps a `pub use` shim, marks' re-export removed, its users import `ws::FpTab`). `in_sight`, `open_on`, `toggle`, `is_open`, `place_items` and a new `in_column` (was `slot(..).col().is_some()`) are called through `ws::bottom::*`, which dispatches to fn pointers `bottom::install` registers (`ws::bottom::register`); synchronous, so behaviour is unchanged (a request signal would run the open later). `dock_w`/`dock_splitter` left in `bottom` (they use its grab/room state, a kit widget would need that state moved too); `devices::right_dock` now takes a `frame` closure and `lib.rs` (shell) adds the width and splitter, so `devices/` no longer uses `bottom`. Zero `crate::bottom` left in the six folders; the ticket's `inspector/mod.rs:254` site is now `inspector/band.rs`. Not compiled.
