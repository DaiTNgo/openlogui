# 20: break the single-item edges (11 pairs)

**Type:** task
**Status:** needs-triage
**Blocked by:** 09
**Related:** 08, ADR 0048 R1, R11, R12; `scripts/feature_graph.py`, `feature-graph.dot`

## Problem

Ticket 08's cycle list. Intended direction (high to low): `palette, mcp, settings, view, spaces, bottom, inspector, compare, search, focus, marks, live, terminal, commands, devices, files, diagnostics, filter, highlight, formats, otel, kit`. The edges below go against it and keep the 22-folder cycle alive.

The rest are single-item edges, one per pair, grouped here (the direction to enforce is the order above; each is a small move).

- `commands` imports `terminal` (`Kind`, `shell::run`): `commands/` runs shell commands on a Terminal. Move `Kind` to `ws` and let `terminal/` register the runner as a callback (`w.shell_runner`) that `commands/engine.rs` calls.
- `devices` imports `commands`: it calls `commands::run::holds`, `commands::android::device_saved`. Move both to `devices/` (they are about Devices, R12), or `ws` callbacks.
- `files` imports `devices`: `COPIES_FOLDER`, `copies_root`, `quick_save`. Constants to `log_core::paths`; `quick_save` through a slot the picker fills.
- `diagnostics`, `live`, `terminal` import `marks`: `marks::write_off_ui` (a generic disk helper: to `log_core`), `marks::{Gone, Kept, Bookmark}` (data types: `log_core::bookmarks`).
- `focus` imports `search`: `Bad, Compiled, ScanStep, Scanner, position_text, wrap_step, SEARCHING`, `search::history`. These are the matcher: `log_core::search`. `search::history` UI stays in `search/`; Focus asks it through a callback, or moves with the Focus Find (R14: Focus Find is `focus/`).
- `formats` imports `diagnostics`: `activity::record(..)` is an event sink: to `ws::activity` (a plain `fn record`), `diagnostics/` reads.
- `formats` imports `highlight`: `panel::mark_fresh`: a signal on `ws` (`w.highlight_fresh`) that `highlight/` observes, or move into `highlight`.
- `highlight` imports `filter`: `scope::starting(&key)`: pure fn on a Scope: `log_core::scope`.
- `marks` imports `focus`: `tabs::note_for(w, rows)`: the note text builder is pure on `Space` rows: `log_core::note`.
- `otel` imports `formats`: `plugins::load`, `plugins_page::{note_read, file_plugin, is_installed, open}`: the plugin registry reads are state: `ws/plugins.rs`; the Open Settings page link is `ws::open_page` (ticket 14).

## Sites (file, item :lines)

#### `devices` → `commands`
- `devices/cmds.rs` — `android::device_saved` :220
- `devices/reload.rs` — `run::holds` :174

#### `commands` → `terminal`
- `commands/actions.rs` — `(module)` :6
- `commands/cmds.rs` — `(module)` :7
- `commands/engine.rs` — `Kind` :12; `shell::run` :471
- `commands/mod.rs` — `(module)` :31
- `commands/run.rs` — `Kind` :20
- `commands/tab.rs` — `Kind` :22; `ansi_text` :527

#### `files` → `devices`
- `files/cache_move.rs` — `COPIES_FOLDER` :13
- `files/disk_sweep.rs` — `copies_root` :69
- `files/picker/quick.rs` — `quick_save` :86

#### `diagnostics` → `marks`
- `diagnostics/save.rs` — `write_off_ui` :135

#### `live` → `marks`
- `live/anchors.rs` — `Gone` :14,34,63; `Kept` :45
- `live/files.rs` — `write_off_ui` :186

#### `terminal` → `marks`
- `terminal/actions.rs` — `Bookmark` :358

#### `focus` → `search`
- `focus/tabs.rs` — `{Bad, Compiled, ScanStep, Scanner, position_text, wrap_step}` :41; `{ScanStep as FindStep, next_scan_step as next_find_step}` :44; `SEARCHING` :963,964; `history::{self, Which}` :1106

#### `formats` → `diagnostics`
- `formats/plugins_page.rs` — `activity::record` :257,326

#### `formats` → `highlight`
- `formats/editor.rs` — `panel::mark_fresh` :703

#### `highlight` → `filter`
- `highlight/panel.rs` — `scope::starting` :76

#### `marks` → `focus`
- `marks/actions.rs` — `tabs::note_for` :73

#### `otel` → `formats`
- `otel/reader.rs` — `plugins::load` :35
- `otel/traces.rs` — `plugins_page::note_read` :431; `plugins_page::file_plugin` :997,1021; `plugins_page::plugin_label` :997; `plugins_page::is_installed` :1021; `plugins_page::open` :1034; `plugins_page::edit_reader` :1053


## Fix (R11)

One commit per bullet; each bullet leaves the build green. Order: pure moves first (`filter`, `focus`, `search`, `marks` data types), then the callbacks (`devices`, `terminal`, `commands`, `formats`).

## Acceptance

- [ ] None of these pairs imports against the order in `commands/`, `devices/`, `files/`, `marks/`, `search/`, `diagnostics/`, `highlight/`, `filter/`, `focus/`, `formats/`, `otel/`, `terminal/` (`python3 scripts/feature_graph.py` lists no such edge)
- [ ] The `cycle:` line in `scripts/layout_allowlist.txt` loses these members or is deleted when the last sub-ticket lands
- [ ] Tests of the touched features pass (related tests only)

## Comments

### 2026-12-21 (branch `layout-c20`, code only, not compiled)

Moved, each with a `// layout shim: ticket 20` at the old path:
- `marks` data (`Bookmark`, `Gone`, `Kept`, `RowMarks`, `Shared`, `runs`) to `log_core::bookmarks`; `write_off_ui` to `ws/disk.rs`: removes `diagnostics`, `live`, `terminal` -> `marks`.
- `filter::scope::starting` to `log_core::scope`: removes `highlight` -> `filter`.
- `focus::tabs::{note, note_for}` to `ws/tab_note.rs`: removes `marks` -> `focus`.
- `Compiled`/`Bad` to `log_core::search`; `Scanner`, `ScanStep`, `next_scan_step`, `wrap_step`, `SEARCHING`, `position_text` to `ws/scanner.rs`: `focus` no longer imports the matcher.
- `activity` to `ws/breadcrumbs.rs`: removes `formats` -> `diagnostics`.
- `mark_fresh` to `ws/fresh.rs`: removes `formats` -> `highlight`.
- `COPIES_FOLDER`, `copies_root` to `files/paths.rs`; reader plugin registry `formats/plugins.rs` to `ws/plugin_registry.rs` (`otel/reader.rs` uses it).

Left:
- `focus` -> `search::history`: the history field and list are UI that belongs to the Search field; needs the Focus Find to move or a callback on `Ws` (touches `ws/state.rs`, shared with the other tickets).
- `commands` -> `terminal` (`Kind`, `shell::run`, `ansi_text`, `project_name`) and `devices` -> `commands` (`holds` needs the Commands drafts, `device_saved` the Android commands file): both need the `Ws` callbacks, not a plain move.
- `files::picker::quick` -> `devices::quick_save`: needs a slot the picker fills.
- `otel/traces` -> `formats::plugins_page` (`note_read`, `file_plugin`, `plugin_label`, `is_installed`, `open`, `edit_reader`): the page's state and Settings link wait for ticket 14 (`ws::open_page`).

### 2026-12-21 re-scope

The "intended direction" and "Fix" above are replaced by `../order.md` (fixed order, allowed and forbidden moves, scope by source folder). No new code in `ws/`, no hooks.

### 2026-12-21 (branch `layout-d20`, code only, not compiled; scope: sources `terminal formats diagnostics bottom otel live commands`)

`back_edges.py` for these folders: 20 files in 13 pairs before, 2 files in 2 pairs after. Moves (order.md numbering):
- diagnostics: `files::paths::{now_ms, config_dir}` read `log_core::files::picker` directly (1); `SpaceKind::is_live()` added in `spaces/entry.rs` (3); the Palette's Toggle Performance Monitor moved to `settings/cmds.rs` (it writes a setting, 2), still last in `registry.rs`.
- live -> mcp: the Device gate for `live.follow_other` is now made by the MCP layer before the call (`mcp/cmds.rs::follow_other_device`), same refusals (4 in effect: the caller owns the policy).
- otel -> bottom: `traces::body(w, in_sight)` takes the Bottom View's `in_sight` as a fn parameter (4).
- formats -> otel: `otel::plugins_changed(tick)` lets the models go when Settings > Plugins moves its tick (the Traces tab calls it); `formats` no longer calls `otel::forget` (2). Models of unaffected Log Spaces are made again too: only at a plugin install, reload or remove.
- formats -> spaces (`plugins_page`): `file_plugin` and `note_read` moved to `otel/reader.rs` (otel already had its own `file_format`); the page keeps `note_last`, and `read_again` counts without naming `Space` (2).
- bottom -> marks: `keep_lists` and the `bottom_view.new_bookmarks` command are called from `lib.rs` as `marks::bookmarks::{keep_lists, add_command}` (2).
- bottom -> focus, inspector, marks (`view.rs`): the tab rows and windows are window furniture holding the tabs of those features: `bottom/view.rs` moved to `shell/bottom_view.rs` (3). `bottom` keeps layout, state and drag-and-drop; the five signals that file read are behind accessors on `Bottom` (`rail_dx_of`, `group_ref`, `lifted`, `dragged`, `plan`), no field widened; a few fns went from `pub(super)` to `pub(crate)` (R3 untouched). The shell charter names it.
- terminal -> commands, live (5 files): `commands::engine::{Sink, shell}` moved to `terminal/exec.rs` (a command runs on a Terminal); the loaded Commands (`all`, `project_name`, `reload`, `reload_now`, the file watcher, `Cmds::loaded`) moved to `commands/loaded.rs`; `ansi_text` to `terminal/ansi.rs`; the console (`actions`, `cmds`, `panel`, `Term`) to `live/console/` because it counts the lines a command caused in the Live Log Space and runs Commands on the Terminal, both below it (move 2: `live` orchestrates). `terminal/` keeps shell, exec, input, Kind and prompt words. The shortcuts are bound again by an effect on the commands' names and keys (`console::install`) instead of a call from `refresh`.

Left (2 files, `formats -> spaces`, `formats -> live`, both `formats/editor/mod.rs`): the editor file holds the other half of "Log Format of a Log Space or file" (set/choose/apply, reading `SpaceEntry`, `schedule_save`, `live::set_format`, `source_formats`...), called by `spaces/` (actions, ask, cmds, show), `shell/status_bar`, `formats/undo.rs` (`Undo::Format`). That half is a Log Space's state (R12), but it also calls `live`, so moving it to `spaces/` adds back edges for ticket 13, and moving it to `live/` adds `spaces -> live` and `formats/undo -> live`. It needs ticket 13's decision on `spaces -> live` first; `formats/undo.rs` would go with it.

### 2026-12-21 layout-w2c (wave 2C, nothing compiled)

`formats -> spaces/live/shell` gone. The half of `formats/editor/mod.rs` that applies a Log Format to a Log Space or file (status bar button, the menus, `set_*_format`, `apply_every`, Undo, `open_file_in_new_space`, reading Log Spaces again) moved to `live/format_apply.rs`, with the "Log Format: Edit for This File..." Command and `Undo::Format` (now `live::Undo::Format`; `formats::Undo` keeps `Plugin`). `formats/editor` keeps the screen and reads `w.spaces` (users, preview files, counts, plugin reread) without naming `spaces`. What the screen asks of Log Spaces (choose a format, read a Log Space again after Save) is `formats::editor::Apply`, three fn pointers made by `live::format_apply::apply()` and passed by `shell/page.rs` to `format_page`. `formats/cmds.rs` deleted; `shell/registry.rs` takes the Command from `live`.
