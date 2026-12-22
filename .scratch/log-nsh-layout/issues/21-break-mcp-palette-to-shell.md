# 21: features must not import `shell` (R1)

**Type:** task
**Status:** resolved
**Blocked by:** 09
**Related:** 08, ADR 0048 R1, R11, R12; `scripts/feature_graph.py`, `feature-graph.dot`

## Problem

Ticket 08's cycle list. Intended direction (high to low): `palette, mcp, settings, view, spaces, bottom, inspector, compare, search, focus, marks, live, terminal, commands, devices, files, diagnostics, filter, highlight, formats, otel, kit`. The edges below go against it and keep the 22-folder cycle alive.

R1 says `shell → features`, never the reverse. Two features import `shell`: `mcp/` calls `shell::left_dock::set_made_by` and `shell::status_bar::state_label`; `palette/` calls `shell::registry::commands()`. (Listed `LAYER (R1)` by the script.)

## Sites (file, item :lines)

#### `mcp` → `shell`
- `mcp/groups.rs` — `left_dock::set_made_by` :336,354
- `mcp/state.rs` — `status_bar::state_label` :229

#### `palette` → `shell`
- `palette/mod.rs` — `registry::commands` :377


## Fix (R11)

- `palette::commands()` asking `shell::registry` is R4 as designed, but the call direction is wrong: `shell` passes the list in when it builds the palette (`palette::new(registry.commands())`), or the registry type lives in `ws` and `shell` fills it.
- `mcp` (`set_made_by`, `state_label`): `ws` exposes who-made-it as state and the label as a `Signal<String>` that `shell/status_bar` writes; `mcp/` reads it.

## Acceptance

- [ ] No `use crate::shell` left in `mcp/`, `palette/` (`python3 scripts/feature_graph.py` lists no such edge)
- [ ] The `cycle:` line in `scripts/layout_allowlist.txt` loses these members or is deleted when the last sub-ticket lands
- [ ] Tests of the touched features pass (related tests only)

## Comments

### Comment (2026-12-21)

Already done by ticket 09: `palette` and `mcp` import no `shell` (`feature_graph.py` lists no such edge). Closed.
