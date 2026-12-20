# 03: Move the flat files into area folders

**Type:** task (pure moves)
**Status:** resolved
**Blocked by:** 01, 02; the 17 `claude/reuse-*` branches merged or dropped

## What to build

- Follow the PRD map, one commit per folder (`git mv`, rename per the map, fix `use crate::…`), so a conflict touches one area only.
- Old public paths that tests use stay as `pub use` in `lib.rs` for this ticket.
- `live_sources` and `follow_browser` join `live/`; `agent_group` joins `mcp/`; `mcp/NOTES.md` leaves `src/`.
- Each moved folder gets its charter (R14, ticket 11) in the same commit; files R12 splits are split here or named in ticket 11.
- Done by one session, in order; no parallel agents (every commit edits `lib.rs`).
- After each folder, run the test binary that covers it (`views`, `devices_files`, `live`, `terminal_commands`, `mcp_otel`), not the whole suite.

- [x] `ls crates/log_nsh/src/*.rs` shows `lib.rs`, `main.rs` only
- [x] No file name inside a folder repeats the folder (`otel/otel_tab.rs`) or ends in `_ui`/`_tab`/`_pane`
- [x] Touched test binaries pass (no new failures vs baseline)

## Comments

Done on branch `layout-03` (from `claude/log-nsh-layout`), no cargo run (compile not checked). 20 folder commits + 1 commit for source-scanning tests + 1 for charters of the four old folders.

Method: `git mv` into the folder, declare in the folder's `mod.rs` (visibility kept: `pub mod` where `lib.rs` had `pub mod`), and `lib.rs` keeps the old path as `pub(crate) use <folder>::<file> as <old>;` (or `pub use` for the old `pub mod`s, so `log_nsh::<old>` in tests holds). Ticket 04 removes these shims.

New folders: `kit/`, `ws/`, `shell/`, `spaces/`, `view/`, `inspector/`, `search/`, `filter/`, `highlight/`, `marks/`, `focus/`, `otel/`, `formats/`, `files/`, `terminal/`, `settings/`, `diagnostics/`, `palette/`. Existing `live/` (+`follow_browser`, `copy_one_file`) and `mcp/` (+`agent_groups`) received files. `mcp/NOTES.md` is now `openspec/specs/mcp-server/NOTES.md` (references in `Cargo.toml`, `mcp/bridge.rs` updated).

Places that differ from design.md section 6 (pure moves, so the file that is the main body of a folder became `mod.rs`; ticket 05 splits):
- `state.rs` -> `ws/mod.rs` (not split into `ids/undo/toast`); `actions.rs` -> `spaces/actions.rs`; `saved.rs` -> `spaces/entry.rs` (store part not split).
- `space.rs` (stayed in `log_nsh`, ticket 02) -> `spaces/timeline.rs`; `file.rs` (stayed) -> `files/reading.rs`; `picker.rs` shim -> `files/paths.rs`.
- Same-name main files are `mod.rs` so old paths keep working with no shim: `search.rs`, `marks.rs`, `otel.rs` (map: `model.rs`), `formats.rs`, `terminal.rs` (map: `console.rs`), `settings.rs` (map: `page.rs`), `diagnostics.rs` (map: `save.rs`), `inspector.rs` (map: `panel.rs`), `palette_ui.rs` -> `palette/mod.rs`.
- `more_cmds.rs` -> `palette/cmds.rs` (a catch-all until ticket 05 dissolves it into each feature's `cmds.rs`; it still breaks R10's `_cmds` spirit by being a catch-all).
- `right_dock.rs` -> `shell/right_dock.rs` whole (its Filter part -> `filter/panel.rs` is a split for ticket 05).
- `time_delta.rs` -> `inspector/time_band.rs` whole; `filter_hl.rs` -> `filter/compute.rs` whole (splits pending, see ticket 11).
- Edited by hand besides the moves: `include_str!/include_bytes!` paths in `kit/fonts.rs`, `kit/themes.rs`, `formats/mod.rs`; removed `use crate::colors;` (kit), `use crate::prefs::{self,..}` -> without `self` (settings) because the same name is now a child module; `tests/views/no_literals.rs` CEILINGS keys and `kit_buttons.rs` read `kit/mod.rs`; `scripts/check_fonts.py` SKIP by path.

Boxes 2 and 3 stay open: files already inside `live/`, `devices/` (`terminal_ui.rs`, `adb_server_ui.rs`, `logcat_advanced_ui.rs`, `adb_tab.rs`) still end in `_ui`/`_tab`; no test binary was run (parallel load).

Compile risks to look at first: a name collision between a `use crate::<x>` and a new child module `<x>` in a `mod.rs` (checked by script for top-level `use`, not for macros); `pub use` of a module whose new `mod` line is not `pub` (built mechanically from `lib.rs`'s old visibility); the `src/kit/mod.rs` test that scans `src` for `Lucide::` and `no_literals` CEILINGS keys.

### Merger run (merge 743063c3 + WIP for nsh 0.10.1, throwaway branch)

Merge was clean, no build fix needed. Run from `crates/log_nsh`, compared with `baseline.md` (40243a9c + WIP):
- `views`: 77 pass, 7 fail, all pre-existing (columns, main_view_scroll, no_literals, settings, spaces_sidebar, time_deltas, view_navigation). `kept_bookmarks_notes` passes.
- `devices_files`: 36 pass, 6 fail, all pre-existing (add_device_dialog, device_files_browse, device_files_edit, device_jump_new, open_a_copy_again, remote_copy_reload). `device_files_transfer` passes.
- `live`: 49 pass, 1 fail: `live_starting_time::live_reads_from_its_starting_time`, also fails on the baseline worktree (pre-existing, not in baseline.md).
- `terminal_commands`: 13 pass.
- `mcp_otel`: 24 pass, 1 fail: `mcp_set_format_every::set_format_every_and_file_write_source_file_log_formats_without_a_card`, also fails on the baseline worktree (pre-existing, not in baseline.md).
New failures: none. Boxes 1 and 2 stay open (see the comment above).

### Comment: review of `layout-review-fixes` (2026-12-21)

Box 2 done: `devices/adb_tab` -> `adb_app`, `devices/adb_server_ui` -> `adb_server`, `live/terminal_ui` -> `terminal_panel`, `live/logcat_advanced_ui` -> `logcat_advanced`; their allowlist lines are gone. `live/held.rs`, `formats/editor.rs`, `spaces/timeline.rs`, `otel/traces.rs` became `<name>/mod.rs` (keep `mod.rs`, ADR R2/R10). The shims `devices::now_ms`, `devices::files_view::sh_quote`, the `hl_template` facade in `lib.rs` (its `SpaceHighlightsExt` is `highlight/effective.rs`) and `lib.rs` `ROW_H` / `Cols` / `SharedSpace` are gone (`ROW_H` is `log_nsh::view::ROW_H`).
