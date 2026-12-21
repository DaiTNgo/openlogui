# 13: break feature edges into `spaces`

**Type:** task
**Status:** needs-triage
**Blocked by:** 09
**Related:** 08, ADR 0048 R1, R11, R12; `scripts/feature_graph.py`, `feature-graph.dot`

## Problem

Ticket 08's cycle list. Intended direction (high to low): `palette, mcp, settings, view, spaces, bottom, inspector, compare, search, focus, marks, live, terminal, commands, devices, files, diagnostics, filter, highlight, formats, otel, kit`. The edges below go against it and keep the 22-folder cycle alive.

`spaces` is a high folder (tab bar, Space list) but 14 lower folders use its data types: `entry::{SpaceEntry, SpaceKind, SourceSpec, SpacesFile, ViewState, CompareSpec, CompareSide, StartKeyword, TabRef, schedule_save}` and `timeline::{Space, SpaceFile, Reading, numbered, of_read, of_arrival_with}`, plus `cleanup::clear`, `warm::check_soon`, `actions::file_path`.

## Sites (file, item :lines)

#### `commands` → `spaces`
- `commands/dock.rs` — `actions::file_path` :178

#### `compare` → `spaces`
- `compare/actions.rs` — `entry::{CompareSide, CompareSpec, SpaceKind, StartKeyword}` :3; `timeline::Space` :4
- `compare/build.rs` — `entry::StartKeyword` :5; `timeline::Space` :7
- `compare/cmds.rs` — `entry::{CompareSide, CompareSpec, StartKeyword}` :6
- `compare/picker.rs` — `entry::{CompareSide, CompareSpec, StartKeyword}` :14
- `compare/state.rs` — `entry::CompareSpec` :3

#### `devices` → `spaces`
- `devices/browser.rs` — `entry::SourceSpec` :37
- `devices/reload.rs` — `entry::SourceSpec` :12,14,15,38; `entry::SpaceEntry` :24,25,227; `entry::SpaceKind` :25,37; `cleanup::undoable` :26

#### `diagnostics` → `spaces`
- `diagnostics/save.rs` — `entry::SpaceKind` :8

#### `files` → `spaces`
- `files/cache_move.rs` — `entry::{SourceSpec, SpacesFile}` :9; `cleanup::clear` :230
- `files/disk_sweep.rs` — `entry::{SourceSpec, SpaceEntry}` :18; `entry::SpacesFile` :61; `entry::{SpaceKind, SpacesFile, ViewState}` :98
- `files/picker/into.rs` — `entry::SpaceKind` :6; `timeline::{numbered, space_name}` :7
- `files/picker/local.rs` — `timeline::{numbered, space_name}` :8
- `files/picker/names.rs` — `timeline::{file_names, numbered}` :6

#### `filter` → `spaces`
- `filter/compute.rs` — `timeline::Space` :839
- `filter/scope.rs` — `entry::SpaceKind` :7; `entry::schedule_save` :28,241; `entry::SpaceEntry` :33,251; `timeline::Space` :278,287

#### `focus` → `spaces`
- `focus/patterns.rs` — `timeline::Space` :91,181,221,235

#### `formats` → `spaces`
- `formats/editor.rs` — `timeline::Space` :24; `entry::SpaceEntry` :401,528,534,568+; `entry::schedule_save` :560,705; `ask::every_file` :611; `timeline::numbered` :696; `timeline::space_name` :696; `entry::SpaceKind` :699,826; `entry::ViewState` :699; `entry::SourceSpec` :700
- `formats/plugins_page.rs` — `timeline::Space` :17

#### `highlight` → `spaces`
- `highlight/panel.rs` — `entry::SpaceEntry` :16; `timeline::Space` :17; `entry::schedule_save` :535,563

#### `inspector` → `spaces`
- `inspector/time_band.rs` — `timeline::Space` :8; `timeline::SpaceFile` :185; `timeline::Reading` :190,297

#### `live` → `spaces`
- `live/browser.rs` — `entry::SourceSpec` :34; `timeline::numbered` :125
- `live/call.rs` — `entry::TabRef` :51; `warm::check_soon` :85
- `live/copy_one_file.rs` — `entry::{SpaceEntry, SpaceKind}` :24; `timeline::Space` :25; `entry::schedule_save` :363; `entry::{SourceSpec, ViewState}` :557
- `live/edit.rs` — `entry::SourceSpec` :27
- `live/follow.rs` — `timeline::numbered` :113
- `live/follow_browser.rs` — `entry::SourceSpec` :28
- `live/format_clock.rs` — `actions::Target` :8,9
- `live/held/file.rs` — `waiting::waiting_text` :399
- `live/held/space.rs` — `timeline::Reading` :30,96,196; `entry::listed_order` :1035
- `live/held.rs` — `timeline::{Space, SpaceFile}` :12
- `live/logcat_edit.rs` — `entry::SourceSpec` :12
- `live/mod.rs` — `entry::{SourceSpec, SpaceEntry, SpaceKind, ViewState}` :49
- `live/new_lines.rs` — `entry::{SourceSpec, SpaceKind}` :25
- `live/order.rs` — `row_order::live_default` :11
- `live/picker.rs` — `entry::SourceSpec` :335,545; `timeline::numbered` :782
- `live/pump.rs` — `warm::check_soon` :75; `timeline::Space` :253,253,330,392
- `live/state.rs` — `entry::SourceSpec` :61
- `live/terminal.rs` — `entry::SourceSpec` :19; `timeline::numbered` :91,225; `actions::Target` :234
- `live/ui.rs` — `actions::{Item, Target}` :9; `actions::order_items` :800; `ask::rename` :813
- `live/watch.rs` — `entry::{SourceSpec, SpaceKind, TabRef}` :21

#### `marks` → `spaces`
- `marks/export.rs` — `timeline::{Reading, Space, SpaceFile}` :525
- `marks/kept.rs` — `entry::{SourceSpec, SpaceEntry, SpaceKind}` :21; `timeline::Space` :22; `entry::{SourceSpec, ViewState}` :380
- `marks/markers.rs` — `timeline::SpaceFile` :459; `timeline::Space` :470; `timeline::Reading` :470

#### `otel` → `spaces`
- `otel/mod.rs` — `timeline::Space` :49
- `otel/model.rs` — `timeline::Space` :3
- `otel/reader.rs` — `timeline::Space` :3

#### `search` → `spaces`
- `search/scan.rs` — `timeline::Space` :4


## Fix (R11)

Move down:
- `timeline::*` (`Space`, `SpaceFile`, `Reading`, constructors) is the UI-free model: to `log_core::space` (ticket 02 moved part of it already; finish).
- `entry::*` data types (`SpaceEntry`, `SpaceKind`, `SourceSpec`, `SpacesFile`, `ViewState`, `CompareSpec`, ...) to `log_core::space_entry` (serde types, no `Ws`).
- `schedule_save(w)`, `warm::check_soon(w)`: stay in `spaces/` as actions; features that need them call a `ws` callback (`w.persist.schedule()`, `w.warm.soon()`) that `spaces/` fills at start. `cleanup::clear` and `actions::file_path` are file helpers: to `files/paths` (ticket 19) or `log_core`.
- `filter/scope.rs`, `formats/editor.rs` and `highlight/panel.rs` edit a `SpaceEntry` and then save: the edit is the feature's, the save goes through the `ws` callback.

## Acceptance

- [ ] No `use crate::spaces` left in `commands/`, `compare/`, `devices/`, `diagnostics/`, `files/`, `filter/`, `focus/`, `formats/`, `highlight/`, `inspector/`, `live/`, `marks/`, `otel/`, `search/` (`python3 scripts/feature_graph.py` lists no such edge)
- [ ] The `cycle:` line in `scripts/layout_allowlist.txt` loses these members or is deleted when the last sub-ticket lands
- [ ] Tests of the touched features pass (related tests only)

## Comments

### Agent, 2026-12-21 (partial)

Moved down: `waiting::waiting_text` and `actions::file_path` to `log_core::space_text`; `row_order::{ENV_LIVE_ORDER, live_default}` and `entry::listed_order` to `log_core::row_order`. Call sites in `live/order.rs`, `live/held/{space,file}.rs`, `commands/dock.rs` updated; `pub use` shims left at the old paths (`// layout shim: ticket 13`).

Left, because each moves a type that still holds UI-layer types and nothing compiles here: `entry::{SpaceEntry, SpaceKind, SourceSpec, SpacesFile, ViewState, CompareSpec, CompareSide, StartKeyword, TabRef}` (hold `filter::compute::Rule`, `focus::tabs::FTab`, `marks::kept::Saved`, `ws::{Cols, ViewId, GroupId}`; `SourceSpec` calls `devices::copies_root` and `live::held` keys) and `timeline::{Space, SpaceFile, Reading}` (use `files::reading`, `live::copy_one_file`, `formats::fields_of`). Those need their field types split into serde-only core types first (a ticket of its own). Also left: `schedule_save` / `warm::check_soon` callbacks on `Ws`, `cleanup::clear` / `undoable` (take `SpaceEntry`), `actions::{Target, Item, order_items}`, `ask::*`. The cycle edges `* -> spaces` therefore remain; follow-up tickets needed.

### 2026-12-21 re-scope

The "intended direction" and "Fix" above are replaced by `../order.md` (fixed order, allowed and forbidden moves, scope by source folder). No new code in `ws/`, no hooks.

### Agent, 2026-12-21 (back edges whose source is `spaces/`: 21 files -> 0)

`python3 .scratch/log-nsh-layout/back_edges.py spaces` printed 21 files in 7 pairs before, `back edges: 0` now. By `order.md`:
- Move 1 (to `log_core`): `Cols`/`ViewCol`/`ManualWidth` (`view_cols`), `FTab` (`focus_tab`), `Saved` (`bookmarks`), the copy's `SourceMap` + companion read/write (`source_map`), `key_of_path`/`command_name`/Browser and Terminal keys (`live`). Users import from `log_core` (no shims left).
- Move 2/3 (owner or split): `ViewState::{fresh, for_new, capture, apply}` is an impl block in `view/view_state.rs`; the Bookmark mirror (`fold`, `fold_entry`) is the model's, `spaces/bookmark_mirror.rs`, `marks::kept` writes it; `warm.rs` -> `live/warm.rs`; `row_order.rs` + the Live branches of `actions.rs` (Order menu items, `move_file`, `sort_files`, `rename`) -> `live/space_ops.rs`.
- Move 3 (window furniture -> `shell/`): `tab_bar.rs`, `close.rs` (close tab, Remove Log Space, put back; `Removed` stays in `spaces/undo.rs`), `open_entry.rs`, `start_spaces.rs` (restore + install of `spaces.json`; `store.rs` keeps the saver), `space_menu.rs` (`menu_items`, `popup_actions`), `show_page`/`close_page` -> `shell/page.rs`, `open_files` command -> `shell/cmds.rs`.

Left / to know: many moved functions are `impl Ws` methods, so callers in `spaces/` (e.g. `undo.rs` -> `w.put_back`, `open.rs`) still call them as methods: the graph sees no edge, but the call goes up at run time. Cutting that needs the callers (`ws::Undo` dispatch) to call the shell, not `spaces`; not done. Not compiled (no cargo, per the job); the tests that name moved paths (`copy_one_file` test) were updated to `log_core::source_map`.

### Agent, 2026-12-21 (wave 2B: sources `live/ spaces/ ws/ command/`: 24 files in 8 pairs -> 2 files in 2 pairs)

`back_edges.py live spaces ws command` printed 24 before, 2 now. Not compiled (no cargo). By `order.md`:
- Move 6 (pages): `ws::show_page` / `ws::close_page` only touch `w.pages` / `w.page`. Effects installed by `compare::install` (Compare shown; Compare closed), `commands::install` (Command tab closed) and `devices::watch_tabs` (Device tab closed, called from `lib.rs`). The user's close (x, close Command) is `shell::page::close_page`: asks the Format editor and Device checks, then `ws::close_page`. Callers in features closing after their own ask or removal call `ws::close_page`.
- Move 6 (tabs): `view::agent_groups::watch_tabs` lets go of the View of an Agent Tab that left `w.tabs`, so `spaces::actions::file_removed` is plain model code (was `shell::close::file_removed`). Same move for a deleted Highlight Template: `spaces::highlights` bumps `Groups::templates_changed(Some(t))`, `view::agent_groups::install_window_rules` reads `take_deleted()` (was a call into `view`).
- Move 2/3: `shell/open_entry.rs` -> `live/open_entry.rs` (a Live one follows; the rest is `spaces::open::open_static_entry`, which `open.rs` calls itself, `existing` there is Static only). Closing tabs (`close_tab`, `close_other_tabs`, `close_all_tabs`) and `activate_tab` -> `view/tabs.rs` (they drop an Agent Tab's View and stop Live reading); `open_group_tab`, `close_agent_tab`, `close_group`, `agent_touched` -> `view/agent_groups.rs`; `go_dormant` -> `live/warm.rs` with `spaces::show::let_go_lines`; the "keep the current line across a re-read" code (`place_of`, `row_for`, `nearest_row`, tests) -> `spaces/keep_line.rs`; `spaces::show::put_loaded` gives a Live starting Scope back as `Started` (the Static branch is read again there; `live::scope::started` applies the Live one); `leave_view` -> `spaces/show.rs`.
- Undo of Remove Log Space is one `Group`: `spaces::Undo::RemoveSpace` (the model), `compare::Undo::Reopen`, `live::Undo::OpenSpace` (the tab that showed). `Removed` lost `compares` and `shown`. New `ws::Undo::Compare` variant.
- Move 4: `live::ui::menu_items(w, t, remove_space)` takes Remove Log Space from `shell`. Toast "Make a new one" is a `ToastAction::Call` (`spaces::open::make_new`, JSON arg); `ToastAction::NewSpace` is gone. `command/ctx.rs` and live repeat the two lines of `show_line` (`spaces::show::show_line` is the one for features above `command/`).

Left (2 files): `live/console/actions.rs` -> `marks` (`/bookmark` writes `Kept` with `marks::actions::change_kept` and its Undo; the console arm cannot get it passed in, it is a `match` in `builtin`), and `spaces/cmds.rs` -> `live::space_ops::rename` (the Rename Command, called also by the Rename card in `spaces/ask.rs`, builds a Live one again from its held lines; a Static one is read again). Cutting them needs `/bookmark` to be a Command of `marks/` that the console lists, and Rename split into a Static Command in `spaces/` plus a Live hook; not done.
Other agents' folders touched (paths only): `formats/editor/mod.rs` (Format editor: `open_entry` -> `spaces::open::open_static_entry`, `shell::page::close_page` -> `ws::close_page`), `devices/{actions,edit,cmds,conn,follow}.rs`, `commands/{actions,cmds}.rs`, `compare/{actions,mod}.rs`, `mcp/{groups,cmds,view_testing}.rs`, `shell/*` call sites.
