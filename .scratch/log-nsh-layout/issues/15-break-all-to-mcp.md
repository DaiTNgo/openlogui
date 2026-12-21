# 15: break feature edges into `mcp`

**Type:** task
**Status:** resolved
**Blocked by:** 09
**Related:** 08, ADR 0048 R1, R11, R12; `scripts/feature_graph.py`, `feature-graph.dot`

## Problem

Ticket 08's cycle list. Intended direction (high to low): `palette, mcp, settings, view, spaces, bottom, inspector, compare, search, focus, marks, live, terminal, commands, devices, files, diagnostics, filter, highlight, formats, otel, kit`. The edges below go against it and keep the 22-folder cycle alive.

`mcp` holds protocol (R5) but eight lower folders call into it: `gate`, `gate::{device_change_allowed, pref_change_allowed}`, `Level` (who may change what), `agent_groups::*` (window rules, looks, `AgentGroup`, `group_colors`), `logbuf`, `status`.

## Sites (file, item :lines)

#### `devices` → `mcp`
- `devices/cmds.rs` — `Level` :24; `gate` :112,181; `gate::device_change_allowed` :212

#### `diagnostics` → `mcp`
- `diagnostics/save.rs` — `logbuf` :7

#### `filter` → `mcp`
- `filter/compute.rs` — `agent_groups::sync_window_rules` :227

#### `highlight` → `mcp`
- `highlight/panel.rs` — `agent_groups::put_highlights_back` :429

#### `live` → `mcp`
- `live/cmds.rs` — `gate` :83; `Level::Devices` :83

#### `settings` → `mcp`
- `settings/cmds.rs` — `gate::pref_change_allowed` :74
- `settings/row.rs` — `status::{self, Status}` :314

#### `spaces` → `mcp`
- `spaces/tab_bar.rs` — `agent_groups::{AgentGroup, GROUPS_MAX, group_colors}` :23

#### `view` → `mcp`
- `view/cmds.rs` — `agent_groups::has_rule` :702; `agent_groups::rule_of` :711; `agent_groups::add_rule` :726; `agent_groups::edit_rule` :739; `agent_groups::remove_rule` :746
- `view/share.rs` — `agent_groups::{ViewLooks, put_user_looks, user_looks}` :21
- `view/testing.rs` — `bridge::{WsBridge, WsHandle}` :8; `bridge::start` :29


## Fix (R11)

- `gate`, `Level`, `device_change_allowed`, `pref_change_allowed`, `status::Status`: the permission rule is state, to `ws/agent.rs`; `mcp/` writes it, features read it. `devices/cmds.rs` and `live/cmds.rs` then ask `w.agent.gate(Level, name)`.
- `agent_groups` (rules, looks) writes view state: by R12 it belongs to `view/` (rules and looks) and `spaces/` (the tab-bar groups). Move the logic there; `mcp/` keeps only the tools that call it. This also clears `filter::sync_window_rules` and `highlight::put_highlights_back`.
- `logbuf`: `diagnostics/` uses a log ring buffer: to `log_core` or `diagnostics/` itself; `mcp/` reads from it, not the reverse.

## Acceptance

- [ ] No `use crate::mcp` left in `devices/`, `diagnostics/`, `filter/`, `highlight/`, `live/`, `settings/`, `spaces/`, `view/` (`python3 scripts/feature_graph.py` lists no such edge)
- [ ] The `cycle:` line in `scripts/layout_allowlist.txt` loses these members or is deleted when the last sub-ticket lands
- [ ] Tests of the touched features pass (related tests only)

## Comments

2026-12-21 (layout-c15, not compiled, no cargo run): moved
- `mcp/gate.rs`, `mcp/status.rs` -> `ws/agent/{gate,status}.rs` (`ws::agent::{Level, gate}`); devices, live, settings, palette call it there.
- `mcp/logbuf.rs`, `mcp/logfile.rs` -> `diagnostics/`.
- `mcp/agent_groups.rs` split: groups, colours, Agent Tab opening/closing -> `spaces/agent_groups.rs` (`Groups` stays the `Ws::groups` type); "Apply to my view", user looks, Highlight Rules -> `view/agent_groups.rs`. filter, highlight, spaces, view, ws call them there.
- `mcp::Undo` variants `Applied`, `ViewHighlights` -> `view::Undo`; the `ws::Undo::Mcp` variant is gone.
- Shims marked `// layout shim: ticket 15` in `mcp/mod.rs` (gate, status, logbuf, Level/gate, Undo, agent_groups) for callers inside `mcp/` and sibling branches.
Left: `view/testing.rs` still uses `mcp::bridge` (feature `testing` only; the bridge is protocol, the hook should move to `mcp/` or `tests/`, own ticket). The permission rule is not yet a `w.agent.gate(..)` method: `ws::agent::gate(w, ..)` is a free fn (no new `Ws` field). Shims and the cycle line in the allowlist stay for the merger.
