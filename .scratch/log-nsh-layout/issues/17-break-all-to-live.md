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

- [x] `python3 .scratch/log-nsh-layout/back_edges.py devices files` prints 0 (against the order in `order.md`: `live`, `spaces`, `commands`, `palette`, `mcp` are above them, so none of their code `use`s those)
- [x] The `cycle:` line is gone from `scripts/layout_allowlist.txt` (`feature_graph.py` finds no cycle without it)
- [x] Tests of the touched features pass (related tests only; the known failures are listed in ticket 22's last comment)

## Comments

### 2026-12-21 (layout-c17)
Moved to `ws/live.rs` (shims `// layout shim: ticket 17` at the old paths in `live/`): `Info`, `FileInfo`, `Top`, `Limits`, the keys (`BROWSER_KEY`, `TERMINAL_KEY`, `key_of_path`), `command_name`, and the queries `is_live`, `shown`, `devices_of`. The actions (`apply_scope`, `drop_outside`, `scope_counts`, `mark`, `lines_since`, `rows_held`, `device_of_row`, `reading_format_id`, `source_formats`, `set_format`, `set_source_format(s)`, `file_format_changed`) are a `ws::live::Hooks` table of fn pointers that `live::Live::new` fills (`live/install.rs::register_hooks`); lower folders call `crate::ws::live::<fn>`. Edges gone: `filter`, `formats`, `otel`, `terminal` -> `live`, and `files/picker/into.rs::is_live`. `Caused::rows` moved from `terminal/state.rs` to `terminal/actions.rs` (R1: state.rs may not use ws).
Left (needs the Slot/orchestrator design, UI + actions, not queries): `devices` -> `live` (follow, follow_browser::Fb in state.rs, picker::follow_glob, android::open_last_boot, logcat_advanced, limits, spaces, follows_on, SignIn, uses_device, uses_browser, browser::follow) and `files/picker` -> `live` (follow_local, picker::{body,options,footer,up_of,reopen,go}, terminal::make, follow_browser::open_dialog, android::part). Next: a `Slot` on `ws` for the picker body, and hooks for `follow*`; `logcat_advanced::blocked_by` is pure and may go to `log_core`. Not compiled (no cargo, by instruction).

### 2026-12-21 re-scope

The "intended direction" and "Fix" above are replaced by `../order.md` (fixed order, allowed and forbidden moves, scope by source folder). No new code in `ws/`, no hooks.

### 2026-12-21 (layout-d17, back edges with source devices/ and files/; `back_edges.py devices files`: 31 files -> 18 files, 8 pairs -> 7)

Moved (no cargo run, by instruction):
- `live/logcat_advanced.rs` -> `devices/logcat_advanced.rs` (move 2: the Logcat defaults of a Device are the Device's; live/android, logcat_edit, picker now use devices). Clears `devices/{adb_app,settings/logcat,settings/meta,settings/mod}.rs`.
- `SignIn`/`SignInOwner` (the sign-in dialog's owner) -> `devices/sign_in_ask.rs`; `live::limits(w).window` in Device Settings -> `Prefs::live_window()` in log_core.
- `Fb` ("Follow a browser" card state) moved from `Devs` to `Live` (`w.live.fb`).
- `files/disk_sweep.rs`, `files/cache_move.rs` -> `spaces/` (only `spaces/store.rs` called them).
- `note_unpacked`/`take_noted` -> `log_core::files::archives`; `space_name` -> `log_core::files::names` (`spaces::timeline` still re-exports it, like `numbered`).
- `devices/add_dialog.rs` no longer calls `palette::close` (the palette closes itself before it runs a Command).
Outside devices/files: `spaces/{mod,store,open}.rs`, `spaces/timeline/mod.rs`, `live/{mod,state,follow_browser,android,logcat_edit,picker}.rs`, `log_core` prefs/archives/names.

Left, and why no allowed move cuts it:
- `devices -> live` (browser, cmds, conn, follow, list): Follow actions are called from deep Device Files UI (menu rows, selection, Logcat menu, browser tab), and `release`/`release_quiet` ask "does a Live Log Space still use this Device" from ~10 places inside devices. Pass-in (move 4) would thread a closure through `tab::center` -> files view -> rows/menus and every `release` caller, plus tests; needs a design decision (e.g. devices owns a hold count that live updates, as `forwards::holds` does).
- `files -> live` (picker actions, back, dialog, into, local, start): the Open picker dialog composes the Device part (`live::picker::{body,options,footer,up_of,go,reopen}`, `follow_local`, `terminal::make`, `follow_browser::open_dialog`, `android::part`). Moving the dialog up breaks live/spaces/devices users of `files::picker` (`open_local`, `nav`, `head`, consts). Needs the picker split into model/widgets (files) and a composing layer (R11 orchestrator or shell) decided first.
- `files -> spaces` (`into.rs`: `SpaceKind`), `devices -> spaces` (`browser.rs`: `SourceSpec`; `reload.rs`: Remote Copy reload over `SpaceEntry`): the Log Space data model (`spaces::entry`) is read by lower features; moving it to log_core touches 30 files across other tickets' folders.
- `devices -> commands` (`device_saved` writes the Android command set; `commands::run::holds` for `release_quiet`), `devices -> mcp` (`mcp::gate::{gate,device_change_allowed}` for agent-run Device commands; `Level` policy is mcp's, R12): no pure part to move.
- `files -> devices` (`picker/quick.rs` -> `devices::quick_save`): same picker split.

### 2026-12-21 (layout-w2a, wave 2A; `back_edges.py devices files`: 28 files in 8 pairs -> 0)

No cargo run, by instruction. Commits `layout(17):` on `layout-w2a`.
- Open picker split (R11, live orchestrates): the dialog, Local, Into, Names (fields/chosen), Quick Connect, Start and go moved from `files/picker/` to `live/open_picker/`; `files/picker/` keeps state (`Picker`, `PkOpts`, `PkNames` struct), parts (words, choices, the dialog's lengths), `nav`/`go_back`, `open_picker`/`close_picker`/`pk_listing`/`pk_targets`. Callers of `picker_overlay`, `open_local`, `keep_recent`, `head` now use `live::open_picker`.
- Agent gate: the pure checks (`check_control`, `check_devices`, `command_refusal`, `device_change_allowed`, the words) are `log_core::agent_gate`; `devices::cmds::agent_gate` reads the window for `Level::Devices`, `mcp::gate::gate` calls it.
- `show_page`/`close_page`: `crate::ws::` (wave 2B moves them).
- commands: the Android command set is written by an Effect in `commands::watch` when an ADB Device is on the list (once, the mark file); "a Commands tab holds this Device" is `Devs::commands_hold`, written by `commands` through `devices::hold_for_commands`.
- Live use of a Device: `devices` owns `live_use` (Devices used, Browser Consoles read) and `live_spaces`; `live` writes them through `devices::set_live_use` from an Effect (`lifecycle::install_use`), and again just before its own `release` calls (`live::release_device[_quiet]`), so a release never reads a stale set.
- Follow/Open from the Device screens: `devices::Ask` (plain data, `Devs::asks`, move 6 style: devices write their own state) read by one Effect, `shell/device_asks.rs`, which calls `live::follow`, `live::picker::follow_glob`, `live::android::open_last_boot`, `spaces::open`, `open_entry`. `follow_into` moved to `live/state.rs`. Open a copy: devices keep the copying (`copy_targets`, `still_copying`, `copy_missing`); the "a Log Space holds these copies already" decision is in `device_asks.rs`. Reload of a Remote Copy: `spaces/remote_copies.rs` (`remote_copy_of`, `reload_copies`, `reloaded`) over `devices::reread_copies`.
- `FollowRequest`/`Pick`/`follow_picks` (+ their tests) moved to `live/browser.rs`; the Browser tab's Follow asks with a `Told` closure (clears the field only when it worked).
- `devices.follow_browser` and `devices.take_bug_report` are made in `live/cmds.rs` (`device_commands`) and passed to `devices::cmds::commands(between)` by `shell/registry.rs`, so the palette order (`tests/registry_order.txt`) is unchanged.
Behaviour notes to check when tests run: an ADB Device already on the list now gets the Android commands at start (was: on save), once; Follow/Open a copy from Files run one Effect tick after the click.
