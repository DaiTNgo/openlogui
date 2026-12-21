# PRD: File and folder layout of `crates/log_nsh` (review 2026-12-21)

Status: needs-triage

Research only: no file was moved. This effort makes `project-organization/04` (draft map) and `maintainability/04` (feature folders) concrete; both now point here.

## Measured (2026-12-21)

| Thing | Finding |
|---|---|
| Top level of `src/` | 93 `.rs` files flat, ~57k lines, plus 7 folders (`bottom`, `commands`, `compare`, `device`, `devices`, `live`, `mcp`, ~47k lines) |
| Grouping by prefix only | `hl_template` / `hl_template_store` / `hl_ui` / `filter_hl`; `otel` / `otel_tab`; `view_bar` / `view_cmds` / `view_nav` / `view_share` / `view_testing`; `term_input` / `term_shell` / `terminal`; `picker` / `picker_ui`; `plugins` / `plugins_ui`; `bookmarks` / `bookmarks_image` / `kept_bookmarks` |
| Suffixes mean the same thing | `_ui`, `_tab`, `_pane` all mean "the screen of"; `_cmds` lives at top level (`view_cmds`, `space_cmds`, `settings_cmds`, `more_cmds`) and inside folders (`compare/cmds`, `devices/cmds`, `mcp/cmds`) |
| `device/` vs `devices/` | Singular = the Device model, SSH/ADB/browser transports, store (10 files, 7.2k lines, **no UI**, only `use crate::picker`). Plural = its screens (18 files, 13.3k lines). The names say nothing of that split |
| Same topic in two places | `live_sources.rs` (rules of a multi-Device Live Log Space) next to `live/sources.rs` (its screen) |
| UI-free code in the UI crate | `device/`, `picker`, `file`, `space`, `archives`, `hl_template_store`, `saved_scope_store`, `live_sources`, `duration_fmt`: no nsh/`Ws` use. `log_core` already has `adb/` and `remote/` they sit on |
| `mod.rs` as a dump | `live/mod.rs` 2.4k lines, `devices/mod.rs` 2.6k; plus `live/held.rs` 4.3k, `devices/settings.rs` 2.6k, `devices/files.rs` 2.2k, `state.rs` 2.8k |
| `lib.rs` | 95 `mod` lines in no order, `pub` and private mixed; crate doc describes the first port ("Filter … not wired") |
| Not code in `src/` | `mcp/NOTES.md` (33 KB) |
| Tests' paths | `log_nsh::{set_open_path, device, probe, mcp, space, tokens, view_testing, themes, picker, file, row_order, otel, live_sources, formats, device_edit, …}` — must keep working during moves |
| Blocker now | 17 `claude/reuse-*` branches, unmerged, last commit minutes ago: every move conflicts with them |

## What is sound (keep it)

- Folders that exist are feature folders (`compare/`, `mcp/`, `live/`, `bottom/`): the direction is right, it stopped half way.
- Module docs (`//!`) name the CONTEXT.md term and the spec/ADR: moves keep them.
- `log_core` has no UI crate in its tree, guarded by `scripts/check_core_deps.sh`.

## Decisions (by common Rust practice; record in ADR, ticket 01)

1. **Feature first, not layer first.** One folder per `CONTEXT.md` area; inside it the model and the screen sit side by side. No `ui/`, `models/`, `utils/` folders.
2. **No suffixes inside a folder.** The folder says the feature, the file says the part: `highlight/{template,store,panel}.rs`, `otel/{mod,tab}.rs`. A feature's Command Palette commands are always `<area>/cmds.rs`.
3. **UI-free goes to `log_core`.** If a module uses no nsh / `Ws` / `cx`, it belongs to the engine (tested without a window). `log_nsh` keeps screens, window state and glue.
4. **`mod.rs` is the surface.** It declares submodules and re-exports; the work lives in named files. Keep `mod.rs` (not `foo.rs + foo/`), as the 7 existing folders do.
5. **Only `lib.rs` and `main.rs` at the top of `src/`.** A new file goes into an area folder.
6. **Moves are pure** (`git mv`, path fixes, `pub use` for old test paths), one commit per area, no behaviour change; splits of big files are later, separate commits.

## Target map

> Superseded in detail by [design.md](design.md): `app/` is split into `ws/` (window state, L2) and `shell/` (frame + registries, L4); `inspector/` and `filter/` are folders of their own; file roles and rules R1–R10 are there. The table below is the first draft.

| Folder | From today |
|---|---|
| `app/` (window, docks, pages) | `state`, `start`, `title`, `page`, `left_dock`, `right_dock`, `status_bar`, `warm`, `activity`, `config_file`, `prefs` |
| `kit/` (builders, Tokens, Theme colors) | `kit`, `overlay_kit`, `layers`, `tokens`, `themes`, `colors`, `fonts`, `os_words` |
| `settings/` | `settings`, `settings_cmds`→`cmds`, `theme_ui`, `font_ui` |
| `spaces/` (Log Spaces, tabs) | `saved`, `space_cmds`→`cmds`, `space_ask`, `space_cleanup`, `tab_bar` (+ `space` UI part if any is left after 02) |
| `view/` (Main View) | `grid`, `col_resize`, `row_order`, `ruler`, `ruler_lens`, `view_bar`→`bar`, `view_nav`→`nav`, `view_cmds`→`cmds`, `view_share`→`share`, `view_testing`→`testing`, `inspector`, `pretty`, `ansi`, `time_delta` |
| `search/` (Search, Filter, Scope) | `search`, `filter_hl`, `scope_ui`→`scope`, `history` |
| `highlight/` | `hl_template`→`template`, `hl_ui`→`panel`, `format_templates_ui`→`format_templates` |
| `formats/` (Log Format, Reader Plugins) | `formats`→`mod`, `log_format_ui`→`editor`, `plugins`, `plugins_ui` |
| `marks/` (Markers, Bookmarks) | `marks`→`mod`, `bookmarks`, `bookmarks_image`, `kept_bookmarks` |
| `focus/` (Focus Tab, Patterns) | `focus_pane`→`pane`, `patterns_tab`→`patterns` |
| `files/` (Open, picker, caches) | `picker_ui`→`picker`, `copy_one_file`, `cache_move`, `index_cache`, `disk_sweep` |
| `palette/` (Command Palette) | `palette_ui`→`mod`, `actions`, `more_cmds`, `cmd_args`, `cmd_ctx` |
| `otel/` | `otel`→`mod`, `otel_tab`→`tab` |
| `terminal/` | `terminal`→`mod`, `term_shell`→`shell`, `term_input`→`input` |
| `diagnostics/` | `diagnostics`→`mod`, `perf_monitor`, `probe`, `program_log` |
| `live/` (kept) | + `follow_browser` |
| `mcp/` (kept) | + `agent_group`; `NOTES.md` → `openspec/` or `docs/` |
| `devices/` (kept, screens only) | — |
| `bottom/`, `commands/`, `compare/` | kept |
| → `log_core` (ticket 02) | `device/`→`log_core::device`, `picker`, `file`, `space`, `archives`, `hl_template_store`, `saved_scope_store`, `live_sources`, `duration_fmt` |

18 folders instead of 93 files + 7 folders. Names match `CONTEXT.md` sections (Spaces, Live, Views, Marking, Canvas/Search/Filter).

## Tickets

| # | Ticket | Type | Blocked by |
|---|---|---|---|
| 01 | ADR: layout rules and the area map | task | — |
| 02 | Move UI-free modules to `log_core` | task | 01 |
| 03 | Move the flat files into area folders | task | 01, 02, reuse branches |
| 04 | `lib.rs` as a map; tests on the new paths | task | 03 |
| 05 | Thin `mod.rs` and split the biggest files | task | 03 |
| 06 | Guard: nothing new at the top of `src/` | task | 03 |
| 07 | "Add a feature" guide and scaffold | task | 03 |
| 08 | R11: no cycles between features | task | 03 |
| 09 | Signals private to their feature (R3 by the compiler) | task | 05 |
| 10 | Feature → test binary map, glossary per folder | task | 03 |
| 11 | A charter in every folder (R14), one-owner check | task | 03 |
| 12 | Break edges into `palette` (command vocabulary moves down) | task | 09 |
| 13 | Break edges into `spaces` | task | 09 |
| 14 | Break edges into `settings` | task | 09 |
| 15 | Break edges into `mcp` | task | 09 |
| 16 | Break edges into `bottom` | task | 09 |
| 17 | Break edges into `live` | task | 09 |
| 18 | Break edges into `view` | task | 09 |
| 19 | Break edges into `files` (incl. `kit`) | task | 09 |
| 20 | Break single-item edges (11 pairs) | task | 09 |
| 21 | `mcp`, `palette` must not import `shell` | task | 09 |
| 22 | Finish R2/R3: state handles, panels in their features, explicit surfaces | task | 09 |

Order: 01 now (paper only). Merge or drop the 17 `reuse-*` branches. Then 02 → 03 in one sitting (one session, sequential: every move edits `lib.rs` and `use crate::…`). 04, 05, 06 after; 05 can run in parallel per file. 07–10 close the gaps a newcomer hits when adding a feature (review 2026-12-21): 08 and 10 right after 03, 09 after 05, 07 last (its example needs the final shape). 11 is written during 03 (each moved folder gets its charter) and checked by 06; R11–R15 were added to ADR 0048 on 2026-12-21.
