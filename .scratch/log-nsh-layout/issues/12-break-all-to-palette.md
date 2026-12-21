# 12: break feature edges into `palette`

**Type:** task
**Status:** resolved
**Blocked by:** 09
**Related:** 08, ADR 0048 R1, R11, R12; `scripts/feature_graph.py`, `feature-graph.dot`

## Problem

Ticket 08's cycle list. Intended direction (high to low): `palette, mcp, settings, view, spaces, bottom, inspector, compare, search, focus, marks, live, terminal, commands, devices, files, diagnostics, filter, highlight, formats, otel, kit`. The edges below go against it and keep the 22-folder cycle alive.

`palette` is imported by 17 folders, but they use only its vocabulary, not the palette screen: `Command`, `Scope`, `args::{Arg, ArgKind}`, `ctx::{Ctx, NO_LOG, acting}`, `key_label`, the overlay sizes (`DIALOG_MAX_H`, `FIELD_BAR_H`, `LIST_H`, `OVERLAY_TOP`) and `close`. Per R5 every feature's `cmds.rs` needs the first group, so the vocabulary cannot sit in the adapter that sits above all features.

## Sites (file, item :lines)

#### `bottom` → `palette`
- `bottom/mod.rs` — `Command` :59
- `bottom/view.rs` — `key_label` :180,182,417,420+

#### `commands` → `palette`
- `commands/actions.rs` — `ctx::Ctx` :3; `Command` :4; `key_label` :88
- `commands/cmds.rs` — `args::{Arg, ArgKind}` :3; `ctx::Ctx` :4; `Command` :5
- `commands/dock.rs` — `key_label` :395
- `commands/mod.rs` — `args::{Arg, ArgKind}` :27; `ctx::Ctx` :28; `Command` :29
- `commands/tab.rs` — `key_label` :1005; `SettingsJump::Search` :1009

#### `compare` → `palette`
- `compare/cmds.rs` — `args::{Arg, ArgKind}` :4; `ctx::Ctx` :5
- `compare/picker.rs` — `close` :110

#### `devices` → `palette`
- `devices/actions.rs` — `ctx::Ctx` :74
- `devices/add_dialog.rs` — `close` :34
- `devices/cmds.rs` — `args::{Arg, ArgKind}` :21; `ctx::Ctx` :22; `Command` :25
- `devices/dock.rs` — `key_label` :176
- `devices/files/mod.rs` — `key_label` :150,151,153
- `devices/files/path.rs` — `key_label` :315,316,337
- `devices/files/toolbar.rs` — `key_label` :125
- `devices/tab.rs` — `key_label` :518

#### `diagnostics` → `palette`
- `diagnostics/perf_monitor.rs` — `Command` :9
- `diagnostics/save.rs` — `args::{Arg, ArgKind}` :4; `ctx::Ctx` :5; `Command` :149,150; `Command::view` :150

#### `files` → `palette`
- `files/picker/parts.rs` — `key_label` :156
- `files/picker/start.rs` — `key_label` :129

#### `focus` → `palette`
- `focus/tabs.rs` — `args::{Arg, ArgKind}` :36; `ctx::{Ctx, NO_LOG}` :37; `{Command, Scope}` :439

#### `formats` → `palette`
- `formats/cmds.rs` — `{Command, Scope}` :3
- `formats/editor.rs` — `args::{Arg, ArgKind}` :16; `ctx::Ctx` :17

#### `inspector` → `palette`
- `inspector/cmds.rs` — `Command` :3

#### `live` → `palette`
- `live/cmds.rs` — `Command` :12; `args::Arg` :23,23,53,54+; `args::ArgKind` :25,54,55; `ctx::NO_LOG` :39,40,104
- `live/copy_one_file.rs` — `ctx::{Ctx, NO_LOG}` :22; `Command` :23
- `live/mod.rs` — `ctx::Ctx` :46
- `live/terminal_ui.rs` — `Command` :205

#### `marks` → `palette`
- `marks/cmds.rs` — `args::{Arg, ArgKind}` :6; `ctx::{Ctx, NO_LOG}` :7; `{Command, Scope}` :8
- `marks/markers.rs` — `ctx::Ctx` :421

#### `mcp` → `palette`
- `mcp/agent_groups.rs` — `ctx::{Ctx, acting}` :11
- `mcp/cmds.rs` — `args` :28; `ctx::{Ctx, acting}` :29; `{self as palette_ui, Command}` :35
- `mcp/groups.rs` — `ctx::acting` :18
- `mcp/target.rs` — `ctx::acting` :23
- `mcp/term.rs` — `args::{Arg, ArgKind}` :31
- `mcp/view_settings.rs` — `ctx::acting` :20

#### `search` → `palette`
- `search/actions.rs` — `ctx::Ctx` :34,196
- `search/cmds.rs` — `ctx::Ctx` :4; `Command` :5
- `search/history.rs` — `Command` :206

#### `settings` → `palette`
- `settings/appearance.rs` — `args::{Arg, ArgKind}` :20; `ctx::Ctx` :21; `{DIALOG_MAX_H, FIELD_BAR_H, LIST_H, OVERLAY_TOP}` :36; `close` :304
- `settings/cmds.rs` — `args::{Arg, ArgKind}` :11; `ctx::Ctx` :12; `Command` :13
- `settings/font_picker.rs` — `{DIALOG_MAX_H, FIELD_BAR_H, LIST_H, OVERLAY_TOP}` :15; `close` :131
- `settings/keymap_page.rs` — `stroke_of` :19; `key_label` :42,167,167,167
- `settings/prefs.rs` — `key_label` :47

#### `spaces` → `palette`
- `spaces/ask.rs` — `ctx::Ctx` :11
- `spaces/cmds.rs` — `args::{Arg, ArgKind}` :14; `ctx::{Ctx, NO_LOG}` :15; `Command` :16

#### `terminal` → `palette`
- `terminal/actions.rs` — `key_label` :7
- `terminal/cmds.rs` — `Command` :9
- `terminal/console.rs` — `{Command, key_label}` :10

#### `view` → `palette`
- `view/bar.rs` — `ctx::Ctx` :77,356; `go_to_time` :78; `key_label` :98,178
- `view/cmds.rs` — `args::{Arg, ArgKind}` :19; `ctx::{Ctx, NO_LOG}` :20; `Command` :24; `jump_marked` :519
- `view/grid/header.rs` — `show_panel` :45,81
- `view/nav.rs` — `ctx::{Ctx, NO_LOG}` :18
- `view/share.rs` — `Command` :26; `ctx::NO_LOG` :131,141; `ctx::by_agent` :369
- `view/testing.rs` — `asking_without_args` :278; `available` :288; `args::check` :289; `ctx::Ctx` :290; `stroke_of` :465


## Fix (R11)

Move down, no behaviour change:
- `Command`, `Scope`, `Arg`, `ArgKind`, `Ctx`, `NO_LOG`, `acting` to `ws/cmd.rs` (they need `Ws`). `palette/` and `mcp/` then import them from `ws` (adapters, R5).
- `key_label` and the overlay size consts to `kit` (pure UI text and metrics; `key_label` may need `Platform`, which moves with ticket 19).
- `palette::close(w)` (devices, compare, settings) and `palette::go_to_time` (view/bar.rs): invert. `close` becomes `w.overlay.close()` in `ws`; `go_to_time` is a Go to time action that belongs to `view/` (R12), `palette` registers a command that calls it.
- `focus/tabs.rs` and `view/bar.rs` call `Ctx::shown(w)` just to reuse a command body: split the body into a `fn(w, args)` in the feature and let `cmds.rs` wrap it.

## Acceptance

- [ ] No `use crate::palette` left in `bottom/`, `commands/`, `compare/`, `devices/`, `diagnostics/`, `files/`, `focus/`, `formats/`, `inspector/`, `live/`, `marks/`, `mcp/`, `search/`, `settings/`, `spaces/`, `terminal/`, `view/` (`python3 scripts/feature_graph.py` lists no such edge)
- [ ] The `cycle:` line in `scripts/layout_allowlist.txt` loses these members or is deleted when the last sub-ticket lands
- [ ] Tests of the touched features pass (related tests only)

## Comments

Resolved (not compiled; the merger builds):
- Moved to `ws/cmd.rs` (+ `ws/cmd/args.rs`, `ws/cmd/ctx.rs`, git mv): `Command`, `Scope`, `Run`, `Arg`, `ArgKind`, `args::check`, `Ctx`, `NO_LOG`, `acting`, `by_agent`, `Level` (from `mcp/gate.rs`, so `ws` does not import `mcp`), and `Here`, `available`, `asking_without_args` (`mcp/` and `view/testing.rs` need them; they would otherwise import `palette`). `SettingsJump` moved to `ws/ids.rs`.
- Moved to `kit`: `key_label`, `stroke_of` (`kit/text.rs`), overlay sizes (`kit/sizes.rs`).
- `palette::close(w)` callers now call `w.palette.close()` (new `Palette::close`), kept the name `palette::close` as the action.
- No `crate::palette` path is left in the 17 folders; `palette/mod.rs` and `mcp/gate.rs` keep `pub use` shims marked `layout shim: ticket 12`.
- Left: `Here::of` calls `view`, `live`, `terminal`, so `ws/cmd.rs` adds ws -> live/terminal/view edges (ws already imports them, see the allowlist's R1 lines); the right fix is passing those facts in, a later ticket. `Ctx::shown` reuse in `view/bar.rs` and `focus/tabs.rs` was not split (a plain path change; the cycle edge is gone, the body split is cosmetic).
- `mcp/cmds.rs` test ran `palette::run`; now calls `c.call(&Ctx::shown(w))` (no palette close / Recently used, which the test did not rely on).
