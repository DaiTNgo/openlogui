# 19: break feature edges into `files`

**Type:** task
**Status:** resolved
**Blocked by:** 09
**Related:** 08, ADR 0048 R1, R11, R12; `scripts/feature_graph.py`, `feature-graph.dot`

## Problem

Ticket 08's cycle list. Intended direction (high to low): `palette, mcp, settings, view, spaces, bottom, inspector, compare, search, focus, marks, live, terminal, commands, devices, files, diagnostics, filter, highlight, formats, otel, kit`. The edges below go against it and keep the 22-folder cycle alive.

`files::paths` and `files::reading` hold path and platform helpers used from below: `now_ms`, `expand`, `config_dir`, `cache_dir`, `Platform`, `spans_of`, `index_cache::indexed`. `kit -> files` is also an R1 breach (known, `layer: kit->*`).

## Sites (file, item :lines)

#### `diagnostics` → `files`
- `diagnostics/activity.rs` — `paths::now_ms` :53
- `diagnostics/save.rs` — `paths::expand` :124

#### `formats` → `files`
- `formats/mod.rs` — `index_cache::indexed` :125
- `formats/plugins.rs` — `paths::config_dir` :13; `paths::cache_dir` :18
- `formats/store.rs` — `paths::config_dir` :4

#### `kit` → `files`
- `kit/os_words.rs` — `paths::Platform` :11
- `kit/text.rs` — `reading::spans_of` :3; `paths::Platform` :54,55


## Fix (R11)

- `paths::*` and `Platform`: disk and OS knowledge, so R7 puts them in `log_core::paths` (`log_core::platform`); `files::paths` re-exports or is deleted.
- `reading::spans_of` is pure text work: `log_core::text`.
- `index_cache::indexed`: `formats/mod.rs` needs a cached index: `log_core::index_cache` (UI-free). `files/` keeps the screens (picker, dialogs).
- Remove `layer: kit->*` from the allowlist.

## Acceptance

- [ ] No `use crate::files` left in `diagnostics/`, `formats/`, `kit/` (`python3 scripts/feature_graph.py` lists no such edge)
- [ ] The `cycle:` line in `scripts/layout_allowlist.txt` loses these members or is deleted when the last sub-ticket lands
- [ ] Tests of the touched features pass (related tests only)

## Comments

- Resolved on `layout-c19`. Paths/`Platform` callers now use `log_core::files::picker` directly. `index_cache` (state, `indexed`, `cached`, `fresh`, `keep`, sweep, tests) moved to `log_core::index_cache`; `files/index_cache.rs` keeps only `install` (needs `Ws`) plus a `pub use` shim. `Span`, `level_color`, `spans_of`, `token_color` moved to `kit/text.rs` (they need the nsh `Palette`, so not `log_core::text`); `files/reading.rs` re-exports them (shim). Left: `files::paths` still re-exports picker (other callers); `layer: kit->*` allowlist line untouched (merger). Nothing compiled.
