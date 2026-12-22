# 04: Target layout: `log_nsh` areas = `CONTEXT.md` areas

**Type:** research
**Status:** needs-triage
**Blocked by:** the 17 open `claude/reuse-*` branches (merge or drop first); maintainability 02

## Problem

`.scratch/maintainability/issues/04` asks for feature folders but leaves the set open. Without a target map each move is argued again, and the folder names drift from the words in `CONTEXT.md`.

## What to decide (draft map, to check against `CONTEXT.md`)

| Area | Today's files (examples) |
|---|---|
| `app/` | `lib`, `main`, `state`, `start`, `title`, `warm`, `prefs`, `settings*`, `config_file` |
| `look/` | `kit`, `overlay_kit`, `layers`, `tokens`, `themes`, `theme_ui`, `colors`, `fonts`, `font_ui`, `os_words` |
| `space/` (Log Space, Main View) | `space*`, `tab_bar`, `view_*`, `grid`, `col_resize`, `row_order`, `ruler*`, `status_bar`, `inspector`, `time_delta`, `pretty`, `ansi` |
| `search/` (Search, Filter, Scope) | `search`, `filter_hl`, `scope_ui`, `saved_scope_store` |
| `highlight/` | `hl_template*`, `hl_ui`, `format_templates_ui` |
| `formats/` (Log Format, Reader Plugins) | `formats`, `log_format_ui`, `plugins*` |
| `marks/` (Markers, Bookmarks) | `marks`, `bookmarks*`, `kept_bookmarks`, `saved` |
| `focus/` (Focus Tab, Patterns) | `focus_pane`, `patterns_tab` |
| `files/` | `file`, `picker*`, `archives`, `copy_one_file`, `cache_move`, `index_cache`, `disk_sweep`, `history` |
| `palette/` (Command Palette) | `palette_ui`, `actions`, `more_cmds`, `cmd_*`, `*_cmds` |
| `otel/`, `terminal/`, `diagnostics/` | `otel*`; `term*`, `terminal`; `diagnostics`, `perf_monitor`, `probe`, `program_log` |
| kept | `bottom/`, `commands/`, `compare/`, `device/`, `devices/`, `live/`, `mcp/` |

Also decide: does `CONTEXT.md` split along the same areas (maintainability 08), so one area = one folder = one glossary file?

- [ ] Map accepted (as an ADR, since it fixes names)
- [ ] maintainability/04 updated to point at it

## Comments

- 2026-12-21: made concrete in `.scratch/log-nsh-layout/` (PRD map + tickets 01–06). Work from there.
