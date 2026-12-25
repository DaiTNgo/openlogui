# 02: `log_core`: an order of modules, and a guard that only lets the cycle shrink

**Type:** task (moves, no behaviour change)

**Status:** steps 1-4 code done worktree-agent-afd42c2412adf0224, tests not run (stopped before any test ran)

**Blocked by:** None. Includes `maintainability/05` as its step 2; unblocks `maintainability/06`.

## Problem

`log_nsh` has an order of folders and a guard. `log_core`, where new logic is told to go (ADR 0048 R15), has neither: `scripts/check_core_deps.sh` only checks for UI crates.

`python3 .scratch/solid-review-2026-12-25/core_deps.py` (from the repo root; tests and comments left out) finds, among 62 top-level modules, **one cycle of 31** (and `hl_template` ↔ `hl_template_store`). `model`, the plainest type, reaches SSH code: `model` → `live` → `remote`.

Two causes:

1. **Pure → I/O**, 10 modules, each for a small type: `model`, `space_view` → `live::BreakMark`; `index` → `live::local::FileId`; `log_format`, `parser`, `formats` → `adb::advanced`; `archive` → `remote::compress`; `unpack` → `remote::estimate::free_bytes`; `workspace` → `remote::{command::PresetFields, browse::join}`; `agent_gate` → `device`.
2. **Pure ↔ pure.** Without those, a cycle of 25 pure modules is left, and `adb`/`live`/`remote`.

## What to build

1. **Guard first.** `scripts/check_core_layers.py` (no cargo), called by `check_layout.sh`: fails on a pure → I/O edge or a module joining a cycle that is not in `layout_allowlist.txt`. Today's edges go in the allowlist, so it can only get shorter.
2. **Pure → I/O**: do `maintainability/05`. I/O is `adb cdp device live live_space remote terminal`.
3. **Pure ↔ pure**, one commit per edge, cheapest first (each is one file):
   - `pattern/of_space.rs` uses `space`: it is about a Space, move it to `space/`.
   - `text_metrics` uses `column::PinnableColumn` only for header widths: move those fns to `column`.
   - `index/meta.rs` uses `filter_index::has_timestamp`: make it a method of `LogEntry`.
   - `LogEntry::from_event` (`model.rs:520`) uses `parser`: move the conversion to `parser`, so `model` imports neither `parser` nor `index`.
   - `view_data` ↔ `space_view`: decide which one owns `ParsedFile`.
4. Run the script again and write down the next edges here. Stop when what is left would need a new abstraction only to please the graph.

Target order, low to high: `model` and text helpers → `parser`, `log_format` → `index`, `filter_index` → `filter`, `search`, `scope`, `pattern` → `space_view`, `space` → I/O.

- [x] The guard fails on a new pure → I/O edge and on a bigger cycle
- [x] No pure module imports an I/O module
- [x] `model` imports no module of `log_core` above it
- [ ] Tests of the touched modules pass

## Step 1 done (2026-12-25)

`scripts/check_core_layers.py` (`--list` prints the graph), called by `check_layout.sh`. In the allowlist: 12 files of 10 pure modules that use I/O (`core-io:`), and one cycle (`core-cycle:`). A line no longer needed is said as a note, not a failure.

The cycle is **36** modules, not 31: `core_deps.py` left out `line_test` for its name and stopped reading a file at its first tests, so it missed `scope` -> `hl_template` and `scope` -> `saved_scope_store` (`scope.rs`, `starting`). New in it: `hl_rule`, `hl_template`, `hl_template_store`, `line_test`, `saved_scope_store`. One more edge for step 3: `starting` could live in `saved_scope_store`.

Proved by adding `model` -> `remote` (fails as I/O) and `units` -> `model` (fails, `units` joins the cycle); both taken out.

## Steps 2 to 4 done (2026-12-25)

Uses of I/O in pure modules: 12 files -> 0. Cycles: one of 36 modules -> one of 4 and one of 2. `model` uses only `breaks`, `clock`, `marker` and `text`.

**Step 2** (`maintainability/05`):

| What | From | To |
|---|---|---|
| The Logcat options (`LogcatLayout`, `STUDIO_FORMAT_ID`, ...) | `adb::advanced` | `logcat` |
| `PresetFields`, `shell_quote`, the checks of a command | `remote::command`, `remote` | `remote_command` |
| `FileId`, `id_of_*`, `is_rotated`, `is_unlinked`; `free_bytes` | `live::local`; `remote::estimate` | `fs_util` (what the OS says of a file; not `index`, which `live` does not need for it) |
| `Compression`, `decoder`, `AsyncBridge` | `remote::compress` | `compress` |
| `BreakKind`, `RestartKind`, `BreakMark` | `live::source`, `live::buffer` | `breaks` |
| `dirname`, `join` | `remote::browse` | `device_path` |
| `agent_gate` | the top | `device::agent_gate` (it is about Devices) |

**Step 3**, one commit per edge: `pattern::of_space` -> `space::patterns`; the Column Header widths -> `column`; `has_timestamp` -> a method of `LogEntry`; `seconds`, `micros`, `arrival_text` -> `clock`; `LogEntry::from_event` -> `LogEvent::into_entry` in `parser`; `ParsedFile` and `FileEntries` -> `parsed_file`, below both `view_data` and `space_view` (and `formats`).

**Step 4**: `scope::starting` -> `saved_scope_store`; `LineSource for IndexedFile` -> `space::patterns`; `line_test` -> `index::line_test`; `live::{splitter, line_time, backward}` -> `stream_lines`, which ended `live` <-> `remote`.

**Shim kept:** `adb::advanced` is a `pub use` of `logcat`: `log_nsh` names it on 17 lines.

### Edges left, and why

- `filter`, `filter_index`, `index`, `scope`. Indexing drops the lines outside the Scope and fills the Filter's columns as it reads (`index` -> `scope::ScopeTest`, `filter_index::FilterIndex`); a Scope is made of Filter conditions (`scope` -> `filter`); the Filter reads its columns through the files' indexes (`filter` -> `filter_index::ViewIndexRead` -> `index::indexing::Indexed`). No single move ends it: it needs a trait for the test of a line, or `filter` and `filter_index` cut in two (the test of a value below `index`, the reading of a view above).
- `hl_template` <-> `hl_template_store`. `SpaceHighlights` takes the store in most of its methods, the store keeps `Template`. `SpaceHighlights` in a file of its own above the store would end it; it is not in the wrong place, and about 14 lines of `log_nsh` name it, so it was left.

### Not proven

- No test has run on this work. `log_core` without its unit tests compiled at the last move (`9006237c`); its unit tests, `log_mcp` and `log_nsh` have not been compiled since the moves.
- `BreakMark` is never made anywhere: the marks kept by `index` and `ParsedFile` are always empty. Left as it was (a removal, not a move).
