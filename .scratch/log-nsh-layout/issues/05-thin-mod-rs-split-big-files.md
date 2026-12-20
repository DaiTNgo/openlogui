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

### Session `layout-05-small-features` (from `layout-04`): terminal, marks, otel, search, diagnostics

One commit per folder; code only, no cargo run (compile not checked). Method: a script moved line ranges (pure moves, no renames), kept doc comments and tests with their code, gave every new file its own `use` lines (names it mentions), `use super::{..}` for siblings' items, and raised items to `pub(super)` only where another new file of the folder uses them. Each `mod.rs` keeps the charter, `mod` lines, `pub use <file>::*`.

New files (`crates/log_nsh/src/`), lines:
- `terminal/`: `state.rs` 434 (+ tests), `cmds.rs` 346, `actions.rs` 362, `console.rs` 717; `mod.rs` 73.
- `marks/`: `model.rs` 177, `state.rs` 140, `actions.rs` 324, `selection.rs` 140, `markers.rs` 739 (+ tests), `markdown.rs` 137; `mod.rs` 32.
- `otel/`: `reader.rs` 409, `model.rs` 339, `snapshot.rs` 161, `assembler.rs` 132; `mod.rs` 93 (entry fns `row_of`, `src_of`, `model_for`, `forget`). `traces.rs` 1378 (1,130 non-test) + `traces/layout.rs` 410 (pure texts, Folds, bar and width math).
- `search/`: `model.rs` 167, `scan.rs` 316 (+ tests), `actions.rs` 235, `paint.rs` 160; `mod.rs` 36.
- `diagnostics/`: `report.rs` 509 (+ tests), `save.rs` 194; `mod.rs` 32.

Risks: (1) test paths changed (`terminal::state::tests`, `marks::markers::tests`, `search::scan::tests`, `diagnostics::report::tests`); (2) glob re-exports of `pub(super)` items, and a sibling import that a local binding shadows, may give unused-import warnings; (3) a private item used in a way the name search missed (macro bodies, `Self::` consts) would need `pub(super)`; (4) `marks::FpTab` re-export moved with `marks/state.rs`; (5) `traces.rs` is a file with a child dir `traces/` (no `traces/mod.rs`).
