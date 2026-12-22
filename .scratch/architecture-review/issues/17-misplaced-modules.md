# 17: Domain types in `saved.rs`, config paths in `picker.rs`, UI globals in core

**Type:** task

**Status:** needs-triage

**Blocked by:** 04 (config layer), `.scratch/maintainability/issues/04,05`

## Problem

- **Persistence schema is the domain model.** `SpaceKind`, `SourceSpec`, `SpaceEntry`, `FileSort` are defined in `log_nsh/src/saved.rs` (2,093 lines) and imported by 38 modules. `live` imports `saved` in 10 files and `saved` imports `live` (a cycle). Every domain rename becomes a file migration; serde aliases leak into business code.
- **`picker.rs` owns `config_dir` and `cache_dir`** (`picker.rs:307, 313`), used 21 + 16 times by every store, plugins and MCP. `live` and `devices` import each other (8 and 5 files).
- **UI state inside core.** `log_core/src/text_metrics.rs:1-40`: font ratios set through process-global atomics by the UI, read during ingest by column fitting and `filter_index/chunk.rs:17`. Core results depend on global UI state; tests become order-dependent. Also `space_view.rs:210-245` (`EmptyCanvas` English copy) in core.

## What to build

- A `model` module for the domain types; `saved.rs` keeps DTOs and migration only.
- A `paths` module (in `log_core` next to `fs_util`, or `log_nsh`) for `config_dir` / `cache_dir`.
- Core measures text in character cells; the UI converts to pixels. UI copy moves to `log_nsh`.

- [ ] No cycle between `saved` and `live`
- [ ] `picker` no longer imported for paths
- [ ] No process-global UI metric read by core
