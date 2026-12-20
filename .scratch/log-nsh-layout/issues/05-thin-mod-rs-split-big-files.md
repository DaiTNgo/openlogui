# 05: Thin `mod.rs` and split the biggest files

**Type:** task (one sub-ticket per file when picked up)
**Status:** needs-triage
**Blocked by:** 03
**Related:** maintainability 03 (`state.rs` / `Ws` split)

## Problem

`live/mod.rs` 2.4k lines and `devices/mod.rs` 2.6k hold the work, not the surface. Biggest files: `live/held.rs` 4.3k, `state.rs` 2.8k, `devices/settings.rs` 2.6k, `log_format_ui` 2.4k, `devices/files.rs` 2.2k, `saved` 2.1k.

## What to build

- Role split per `design.md` §3: each feature gets `state.rs` (its signals, taken out of `Ws`), `actions.rs` (the one writer), screens, `cmds.rs`; `ws::Undo` becomes a wrapper of per-feature `Undo` types (R6).
- `more_cmds.rs` dissolved into `search/`, `marks/`, `files/`, `inspector/` `cmds.rs`; `shell/registry.rs` is the one list (R4).
- Submodules made private (`mod x;`, not `pub mod`), so R2 is checked by the compiler.

- `mod.rs` keeps declarations, re-exports and the area's entry function; the rest moves to named files.
- Each file above split along its own sections (its `//!` and `// ---` headings), no logic change, tests unchanged.
- Can run as parallel sessions, one file each (code + commit only).

- [ ] No `mod.rs` over ~400 lines
- [ ] No file over ~1,500 lines of non-test code, or a note why

## Comments

Branch `layout-05-cmds-r12` (from `layout-04`), code only, nothing compiled:
- `palette/cmds.rs` (old `more_cmds.rs`) dissolved: Quick Connect -> `files/cmds.rs` (`quick_connect`, no Command of its own); Regex -> `search/cmds.rs`; Markers, Text Highlights, Bookmarks -> `marks/cmds.rs`; Log Format of the file shown -> `formats/cmds.rs`; Pretty -> `inspector/cmds.rs`; Devices' already in `devices/cmds.rs`. Command ids, titles, keys unchanged.
- `shell/registry.rs` is the one list of features' `commands()` (spaces, settings, search, marks, diagnostics, formats, inspector, devices, perf monitor); `palette::builtin()` ends with `shell::registry::commands()`. `palette::cmds::install` and its call in `lib.rs` are gone (the commands are in `builtin()`, same order). Not yet in the registry: pages, right-dock panels, Bottom View groups, Settings pages; `view/`, `compare/`, `mcp/` commands still come from `palette::builtin()` itself.
## Comment: live/ split (branch layout-05-live)

`live/held.rs` (4.3k) is now a 44-line surface plus `held/limits.rs`, `held/text.rs`, `held/file.rs`, `held/space.rs` and `held/tests.rs` (the one test module, with its shared helpers).
`live/mod.rs` (2.4k) is now 113 lines (docs, `mod`, re-exports, `TICK`) plus `state.rs`, `follow.rs`, `cache.rs`, `lifecycle.rs`, `pump.rs`, `anchors.rs`, `controls.rs`, `format_clock.rs`, `order.rs`, `files.rs`, `install.rs`, `cmds.rs`.
Pure moves; private items became `pub(super)`; the parent re-exports each name explicitly so callers did not change. Not compiled (no cargo, by request).
**devices/ split (branch `layout-05-devices`, not compiled):**
- `devices/mod.rs` (69 lines) now declares and re-exports; code moved to `state.rs` 406, `conn.rs` 447, `nav.rs` 115, `transfers.rs` 171 (+ its test), `follow.rs` 175, `reload.rs` 238, `fileops.rs` 183, `list.rs` 448, `shell.rs` 233, `actions.rs` 136.
- `devices/settings/`: `mod.rs` 292, `adb_server`, `fields`, `connect`, `test_row`, `sign_in`, `forwards`, `route` (+ tests), `meta`, `adb`, `pair`, `logcat`.
- `devices/files/`: `mod.rs` 202, `panel`, `toolbar`, `path`, `dialogs`, `filter`, `selection`, `list`, `logcat`, `menus`, `rows` (+ test), `transfers`.
- Moves only. Private items became `pub(super)`; old `pub(super)` items in settings children became `pub(in crate::devices)`; `super::x` in moved code became `crate::devices::x`.
`spaces/` and `formats/` done on branch `layout-05-spaces-formats` (from `layout-04`), no cargo run (compile not checked). New files in `crates/log_nsh/src/`:

- `formats/built_ins.rs` (65), `formats/store.rs` (91): `formats/mod.rs` 526 -> 385.
- `formats/editor/page.rs` (780), `formats/editor/telemetry.rs` (742): `formats/editor.rs` 2376 -> 866, re-exports both with `pub use`.
- `spaces/store.rs` (186): saving and reading `spaces.json` out of `entry.rs` (2093 -> 1919, re-exported from `entry`).
- `spaces/timeline/levels.rs` (88), `spaces/timeline/scan.rs` (199): `timeline.rs` 2437 -> 2160 (about 1,410 non-test).
### Session `layout-05-small-features` (from `layout-04`): terminal, marks, otel, search, diagnostics

One commit per folder; code only, no cargo run (compile not checked). Method: a script moved line ranges (pure moves, no renames), kept doc comments and tests with their code, gave every new file its own `use` lines (names it mentions), `use super::{..}` for siblings' items, and raised items to `pub(super)` only where another new file of the folder uses them. Each `mod.rs` keeps the charter, `mod` lines, `pub use <file>::*`.

New files (`crates/log_nsh/src/`), lines:
- `terminal/`: `state.rs` 434 (+ tests), `cmds.rs` 346, `actions.rs` 362, `console.rs` 717; `mod.rs` 73.
- `marks/`: `model.rs` 177, `state.rs` 140, `actions.rs` 324, `selection.rs` 140, `markers.rs` 739 (+ tests), `markdown.rs` 137; `mod.rs` 32.
- `otel/`: `reader.rs` 409, `model.rs` 339, `snapshot.rs` 161, `assembler.rs` 132; `mod.rs` 93 (entry fns `row_of`, `src_of`, `model_for`, `forget`). `traces.rs` 1378 (1,130 non-test) + `traces/layout.rs` 410 (pure texts, Folds, bar and width math).
- `search/`: `model.rs` 167, `scan.rs` 316 (+ tests), `actions.rs` 235, `paint.rs` 160; `mod.rs` 36.
- `diagnostics/`: `report.rs` 509 (+ tests), `save.rs` 194; `mod.rs` 32.

Risks: (1) test paths changed (`terminal::state::tests`, `marks::markers::tests`, `search::scan::tests`, `diagnostics::report::tests`); (2) glob re-exports of `pub(super)` items, and a sibling import that a local binding shadows, may give unused-import warnings; (3) a private item used in a way the name search missed (macro bodies, `Self::` consts) would need `pub(super)`; (4) `marks::FpTab` re-export moved with `marks/state.rs`; (5) `traces.rs` is a file with a child dir `traces/` (no `traces/mod.rs`).
### Comment: branch `layout-05-view-kit` (from `layout-04`), view/kit part

One commit per file, no cargo run. Pure moves by script (line ranges, imports re-derived per new file); `mod.rs` keeps charter, `mod` lines, `pub use x::*` and entry fns (and the `kit` and `view/grid` tests). Private items used across new files became `pub(crate)` (also struct fields and inherent methods used across files).

New files: `compare/{state,actions}.rs`; `bottom/{state,actions,cmds}.rs`; `commands/{state,actions,cmds}.rs`; `settings/{state,actions,page,row,keymap_page,formats_page}.rs`; `view/grid/{mod,cache,widths,gutter,row,header,list,frame,ruler_lanes}.rs` (`grid.rs` became the folder `grid/`); `files/picker/{mod,state,into,names,parts,local,start,back,quick,dialog}.rs` (`picker.rs` became a folder); `kit/{families,sizes,shapes,text,numbers,buttons,controls,dialogs,scroll_bars}.rs`. Largest new file: `view/grid` none over 320 lines, `kit/buttons.rs` 341, `commands/actions.rs` 427, `settings/row.rs` 423. `mod.rs` sizes: compare 38, bottom 127, commands 45, settings 32, kit 137, grid 205 (tests), picker 47.

Tests that scan source were updated: `no_literals` (`KIT_OWN` list replaces the `kit/mod.rs` skip), `kit_buttons` (reads all `kit/*.rs`), `scripts/check_fonts.py` (SKIP list).

Risks (not compiled): glob-vs-glob name clashes now that `use super::*` and `use crate::kit::*` meet in the new files; private items I did not detect as shared; `pub use x::*` of `pub(crate)` items (warnings only); `use super::*` in children of `bottom/` and `commands/` still relies on the `use` lines kept in their `mod.rs`.

### Merger run (all 05 branches merged after layout-04, guards, layout-10)

Merge conflicts: ticket files (kept every Comment) and `marks/mod.rs` (took `layout-05-small-features`' thin `mod.rs` and kept `pub(crate) mod cmds;` from `layout-05-cmds-r12`).

Compile errors from the splits, fixed in commit `layout 05: fix build after merging the splits` (about 137 errors, smallest changes, splits kept):
- `bottom`: `fix_open`, `auto_show`, `watch_telemetry`, `toggle_part`, `COMMANDS`, `move_command` made `pub(super)`; `Slot` imported explicitly in `bottom/actions.rs` and `state.rs` (prelude glob vs `super::*` glob).
- `devices`: explicit `pub use state::View;` and `pub use nav::list;` in `devices/mod.rs`, `segments` in `devices/settings/mod.rs` (glob-vs-glob ambiguity with the nsh prelude and kit).
- `files/picker`: `picker_dialog` `pub(super)`, `IntoRow` `pub(crate)`.
- `marks`: orphan doc comment removed from `actions.rs` (`neighbour` lives in `selection.rs`); paths to `view::delta::card_span`, `log_core::duration_fmt::Span`, `marks::cmds::highlight_color`; test module of `markers.rs` imports `SharedSpace`, `ValueState`.
- `view/grid/mod.rs`: `pub use list::ROW_H` (re-exported by `lib.rs`).

Results after the fixes: `lib` 626 pass; `views`, `devices_files`, `live`, `terminal_commands`, `mcp_otel` exactly as the baseline plus the two known pre-existing failures (see ticket 04's merger comment for the list). No new failures. Guards: `check_charters.py` ok; `check_layout.sh` and `feature_graph.py` report 8 new R1 findings (the `state.rs` files import `ws`, `palette`/`mcp` import `shell`) for the guard tickets.

### Comment: role part done in branch `layout-09` (ticket 09)

`ws/mod.rs` (2.8k) is now `Ws` + `new()` (232 lines) with `ids.rs`, `toast.rs`, `undo.rs`; the open/close/show actions moved to `spaces/`, columns, Go to time and Agent Tab Views to `view/`, picker actions to `files/picker/actions.rs`; `ws::Undo` wraps per-feature Undo types (R6); the 8 R1 findings are fixed. The grouping of `Ws`'s bare signals into `<Area>State` handles and the last private-module pass are still open: see ticket 09 Comments.

### Comment: review of `layout-review-fixes` (2026-12-21)

`palette/mod.rs` 1,200 -> 65 lines (`card`, `command`, `state`, `actions`, `keys`, `rank`, `cmds`, `tests`). `palette::builtin()` is gone: each owner lists its commands (`shell/cmds.rs` Workspace/Dock/Panel, `compare`, `filter` Scope and Filter, `search`, `view` Columns and Navigate, `inspector`, `marks`, `highlight/cmds.rs`, `focus/cmds.rs`, `settings` Appearance) and `shell/registry.rs` lists them. The palette's "All commands" order is user-visible, so the registry is not sorted by feature; its pieces sit where the old `builtin()` had them, and `tests/registry_order.txt` pins the 94 ids (with group, title, key, keymap, flags) as they were before. `formats/mod.rs` 387 -> 25 lines, `inspector/mod.rs` 348 -> 23, `mcp/mod.rs` 323 -> 44. The box "No `mod.rs` over ~400 lines" stays open: the four role folders' `mod.rs` (`spaces/timeline` 2,160, `otel/traces` 1,378, `formats/editor` 872, `devices/settings` 293) are ticket 22.
