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

`spaces/` and `formats/` done on branch `layout-05-spaces-formats` (from `layout-04`), no cargo run (compile not checked). New files in `crates/log_nsh/src/`:

- `formats/built_ins.rs` (65), `formats/store.rs` (91): `formats/mod.rs` 526 -> 385.
- `formats/editor/page.rs` (780), `formats/editor/telemetry.rs` (742): `formats/editor.rs` 2376 -> 866, re-exports both with `pub use`.
- `spaces/store.rs` (186): saving and reading `spaces.json` out of `entry.rs` (2093 -> 1919, re-exported from `entry`).
- `spaces/timeline/levels.rs` (88), `spaces/timeline/scan.rs` (199): `timeline.rs` 2437 -> 2160 (about 1,410 non-test).
