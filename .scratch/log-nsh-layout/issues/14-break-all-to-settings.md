# 14: break feature edges into `settings`

**Type:** task
**Status:** needs-triage
**Blocked by:** 09
**Related:** 08, ADR 0048 R1, R11, R12; `scripts/feature_graph.py`, `feature-graph.dot`

## Problem

Ticket 08's cycle list. Intended direction (high to low): `palette, mcp, settings, view, spaces, bottom, inspector, compare, search, focus, marks, live, terminal, commands, devices, files, diagnostics, filter, highlight, formats, otel, kit`. The edges below go against it and keep the 22-folder cycle alive.

Nine folders reach into `settings` for three things: preference keys and values (`prefs::{Prefs, EDITOR, FILES_FOLLOW, MCP_DEVICES, DOWNLOAD_DIR, ...}`), opening a page (`open(w, SetPage::..)`), and writing one preference (`set_value(w, key, v)`, `cmds::value_now`).

## Sites (file, item :lines)

#### `commands` → `settings`
- `commands/tab.rs` — `open` :1010; `prefs::SetPage` :1010

#### `devices` → `settings`
- `devices/edit.rs` — `prefs::EDITOR` :356
- `devices/list.rs` — `prefs::FILES_FOLLOW` :114
- `devices/settings/meta.rs` — `prefs::MCP_DEVICES` :123; `open` :132; `prefs::SetPage` :132
- `devices/settings/mod.rs` — `prefs::MCP_DEVICES` :184
- `devices/xfer.rs` — `prefs::XFER_AT_ONCE` :18

#### `diagnostics` → `settings`
- `diagnostics/perf_monitor.rs` — `prefs::Prefs` :10; `set_value` :73

#### `files` → `settings`
- `files/paths.rs` — `prefs::Prefs` :10; `prefs::DOWNLOAD_DIR` :10

#### `focus` → `settings`
- `focus/tabs.rs` — `set_value` :455,1099

#### `formats` → `settings`
- `formats/editor/page.rs` — `open` :137
- `formats/editor/telemetry.rs` — `open` :53
- `formats/editor.rs` — `prefs::SetPage` :22; `open` :247
- `formats/plugins_page.rs` — `open` :359; `prefs::SetPage` :359

#### `highlight` → `settings`
- `highlight/panel.rs` — `open` :219; `prefs::SetPage` :219

#### `inspector` → `settings`
- `inspector/mod.rs` — `set_value` :57

#### `view` → `settings`
- `view/testing.rs` — `cmds::value_now` :451; `set_value` :457


## Fix (R11)

- `prefs` (the `Prefs` store, key consts, `SetPage`) to `ws/prefs.rs` (state and ids, R11). `Prefs::load` reads disk: the load stays in `log_core` (R7), `ws` holds the typed keys.
- `open(w, SetPage)`: `ws::Ws::open_page(Page::Settings(SetPage))` (a `Page` is already in the R4 registry design); `settings/` handles it.
- `set_value(w, key, v)`: `w.prefs.set(key, v)` in `ws`; `settings/` observes the change to persist.
- `view/testing.rs` calling `settings::cmds::value_now` goes through `ws::prefs` as well, or through the command with `Ctx`.

## Acceptance

- [ ] No `use crate::settings` left in `commands/`, `devices/`, `diagnostics/`, `files/`, `focus/`, `formats/`, `highlight/`, `inspector/`, `view/` (`python3 scripts/feature_graph.py` lists no such edge)
- [ ] The `cycle:` line in `scripts/layout_allowlist.txt` loses these members or is deleted when the last sub-ticket lands
- [ ] Tests of the touched features pass (related tests only)

## Comments
