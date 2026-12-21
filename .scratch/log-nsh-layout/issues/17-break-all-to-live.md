# 17: break feature edges into `live`

**Type:** task
**Status:** needs-triage
**Blocked by:** 09
**Related:** 08, ADR 0048 R1, R11, R12; `scripts/feature_graph.py`, `feature-graph.dot`

## Problem

Ticket 08's cycle list. Intended direction (high to low): `palette, mcp, settings, view, spaces, bottom, inspector, compare, search, focus, marks, live, terminal, commands, devices, files, diagnostics, filter, highlight, formats, otel, kit`. The edges below go against it and keep the 22-folder cycle alive.

`live` is a high folder (follow, scope, browser) but six lower folders call it: `is_live`, `shown`, `devices_of`, `apply_scope`, `scope_counts`, `drop_outside`, `reading_format_id`, `source_formats`, `file_format_changed`, `mark`, `lines_since`, `device_of_row`, `picker::*`, `browser::follow`, `uses_browser`, `Info`, `FileInfo`.

## Sites (file, item :lines)

#### `devices` → `live`
- `devices/adb_tab.rs` — `logcat_advanced_ui::blocked_by` :199
- `devices/browser.rs` — `uses_browser` :254; `browser::follow` :293; `spaces` :445
- `devices/cmds.rs` — `shown` :95; `devices_of` :95; `spaces` :412
- `devices/conn.rs` — `uses_device` :352
- `devices/follow.rs` — `follow` :18,155; `android::open_last_boot` :167
- `devices/list.rs` — `spaces` :117; `follows_on` :117; `picker::follow_glob` :160
- `devices/reload.rs` — `SignIn` :155; `SignInOwner::Reload` :155
- `devices/settings/logcat.rs` — `logcat_advanced_ui` :62; `limits` :88
- `devices/settings/meta.rs` — `logcat_advanced_ui::blocked_by` :199
- `devices/settings/mod.rs` — `logcat_advanced_ui::blocked_by` :264
- `devices/state.rs` — `follow_browser::Fb` :345,366

#### `files` → `live`
- `files/picker/back.rs` — `picker::up_of` :34
- `files/picker/dialog.rs` — `picker::body` :193; `picker::options` :219; `picker::footer` :241
- `files/picker/into.rs` — `is_live` :20; `follow_local` :48
- `files/picker/local.rs` — `follow_local` :128
- `files/picker/start.rs` — `follow_local` :21; `picker::reopen` :25; `terminal::make` :75; `follow_browser::open_dialog` :77; `android::part` :133

#### `filter` → `live`
- `filter/scope.rs` — `apply_scope` :30,244; `drop_outside` :416; `scope_counts` :445,466

#### `formats` → `live`
- `formats/editor.rs` — `reading_format_id` :356,440,678; `file_format_changed` :404; `source_formats` :437,488,599,633+; `FileInfo` :457; `held::key_of_path` :460; `command_name` :461; `held::BROWSER_KEY` :462; `held::LOGCAT_KEY` :463; `held::TERMINAL_KEY` :464; `set_format` :600,679; `set_source_formats` :603,635,672; `set_source_format` :654

#### `otel` → `live`
- `otel/traces.rs` — `is_live` :146

#### `terminal` → `live`
- `terminal/actions.rs` — `mark` :157; `lines_since` :181
- `terminal/state.rs` — `device_of_row` :59; `Info` :65,285; `shown` :128; `rows_held` :224


## Fix (R11)

- Read-only queries (`is_live`, `shown`, `devices_of`, `Info`, `FileInfo`, `device_of_row`, `mark`, `lines_since`, `scope_counts`): to a `ws/live.rs` view of the live registry (a `Signal<LiveInfo>` plus plain query fns); `live/` writes it (R3).
- Actions the lower folders trigger (`apply_scope`, `drop_outside`, `file_format_changed`, `browser::follow`): register as callbacks on `ws` (`w.live_hooks`) filled by `live/`, or make `filter/scope.rs` and `formats/editor.rs` only emit the change and let `live/` listen.
- `files/picker` shows the live picker body: either `files` hosts a slot (`Slot<w>` the live feature fills), or `live/picker` moves to a third feature `open/` that orchestrates both (R11). Prefer the slot.

## Acceptance

- [ ] No `use crate::live` left in `devices/`, `files/`, `filter/`, `formats/`, `otel/`, `terminal/` (`python3 scripts/feature_graph.py` lists no such edge)
- [ ] The `cycle:` line in `scripts/layout_allowlist.txt` loses these members or is deleted when the last sub-ticket lands
- [ ] Tests of the touched features pass (related tests only)

## Comments

### 2026-12-21 (layout-c17)
Moved to `ws/live.rs` (shims `// layout shim: ticket 17` at the old paths in `live/`): `Info`, `FileInfo`, `Top`, `Limits`, the keys (`BROWSER_KEY`, `TERMINAL_KEY`, `key_of_path`), `command_name`, and the queries `is_live`, `shown`, `devices_of`. The actions (`apply_scope`, `drop_outside`, `scope_counts`, `mark`, `lines_since`, `rows_held`, `device_of_row`, `reading_format_id`, `source_formats`, `set_format`, `set_source_format(s)`, `file_format_changed`) are a `ws::live::Hooks` table of fn pointers that `live::Live::new` fills (`live/install.rs::register_hooks`); lower folders call `crate::ws::live::<fn>`. Edges gone: `filter`, `formats`, `otel`, `terminal` -> `live`, and `files/picker/into.rs::is_live`. `Caused::rows` moved from `terminal/state.rs` to `terminal/actions.rs` (R1: state.rs may not use ws).
Left (needs the Slot/orchestrator design, UI + actions, not queries): `devices` -> `live` (follow, follow_browser::Fb in state.rs, picker::follow_glob, android::open_last_boot, logcat_advanced, limits, spaces, follows_on, SignIn, uses_device, uses_browser, browser::follow) and `files/picker` -> `live` (follow_local, picker::{body,options,footer,up_of,reopen,go}, terminal::make, follow_browser::open_dialog, android::part). Next: a `Slot` on `ws` for the picker body, and hooks for `follow*`; `logcat_advanced::blocked_by` is pure and may go to `log_core`. Not compiled (no cargo, by instruction).

### 2026-12-21 re-scope

The "intended direction" and "Fix" above are replaced by `../order.md` (fixed order, allowed and forbidden moves, scope by source folder). No new code in `ws/`, no hooks.
