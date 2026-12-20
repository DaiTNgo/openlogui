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

### Comment: branch `layout-05-view-kit` (from `layout-04`), view/kit part

One commit per file, no cargo run. Pure moves by script (line ranges, imports re-derived per new file); `mod.rs` keeps charter, `mod` lines, `pub use x::*` and entry fns (and the `kit` and `view/grid` tests). Private items used across new files became `pub(crate)` (also struct fields and inherent methods used across files).

New files: `compare/{state,actions}.rs`; `bottom/{state,actions,cmds}.rs`; `commands/{state,actions,cmds}.rs`; `settings/{state,actions,page,row,keymap_page,formats_page}.rs`; `view/grid/{mod,cache,widths,gutter,row,header,list,frame,ruler_lanes}.rs` (`grid.rs` became the folder `grid/`); `files/picker/{mod,state,into,names,parts,local,start,back,quick,dialog}.rs` (`picker.rs` became a folder); `kit/{families,sizes,shapes,text,numbers,buttons,controls,dialogs,scroll_bars}.rs`. Largest new file: `view/grid` none over 320 lines, `kit/buttons.rs` 341, `commands/actions.rs` 427, `settings/row.rs` 423. `mod.rs` sizes: compare 38, bottom 127, commands 45, settings 32, kit 137, grid 205 (tests), picker 47.

Tests that scan source were updated: `no_literals` (`KIT_OWN` list replaces the `kit/mod.rs` skip), `kit_buttons` (reads all `kit/*.rs`), `scripts/check_fonts.py` (SKIP list).

Risks (not compiled): glob-vs-glob name clashes now that `use super::*` and `use crate::kit::*` meet in the new files; private items I did not detect as shared; `pub use x::*` of `pub(crate)` items (warnings only); `use super::*` in children of `bottom/` and `commands/` still relies on the `use` lines kept in their `mod.rs`.
