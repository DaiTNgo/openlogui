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

**devices/ split (branch `layout-05-devices`, not compiled):**
- `devices/mod.rs` (69 lines) now declares and re-exports; code moved to `state.rs` 406, `conn.rs` 447, `nav.rs` 115, `transfers.rs` 171 (+ its test), `follow.rs` 175, `reload.rs` 238, `fileops.rs` 183, `list.rs` 448, `shell.rs` 233, `actions.rs` 136.
- `devices/settings/`: `mod.rs` 292, `adb_server`, `fields`, `connect`, `test_row`, `sign_in`, `forwards`, `route` (+ tests), `meta`, `adb`, `pair`, `logcat`.
- `devices/files/`: `mod.rs` 202, `panel`, `toolbar`, `path`, `dialogs`, `filter`, `selection`, `list`, `logcat`, `menus`, `rows` (+ test), `transfers`.
- Moves only. Private items became `pub(super)`; old `pub(super)` items in settings children became `pub(in crate::devices)`; `super::x` in moved code became `crate::devices::x`.
