# 02: `log_core`: an order of modules, and a guard that only lets the cycle shrink

**Type:** task (moves, no behaviour change)

**Status:** step 1 code done worktree-agent-aec74735c09e2f57b, tests not run; steps 2-4 open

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
- [ ] No pure module imports an I/O module
- [ ] `model` imports no module of `log_core` above it
- [ ] Tests of the touched modules pass

## Step 1 done (2026-12-25)

`scripts/check_core_layers.py` (`--list` prints the graph), called by `check_layout.sh`. In the allowlist: 12 files of 10 pure modules that use I/O (`core-io:`), and one cycle (`core-cycle:`). A line no longer needed is said as a note, not a failure.

The cycle is **36** modules, not 31: `core_deps.py` left out `line_test` for its name and stopped reading a file at its first tests, so it missed `scope` -> `hl_template` and `scope` -> `saved_scope_store` (`scope.rs`, `starting`). New in it: `hl_rule`, `hl_template`, `hl_template_store`, `line_test`, `saved_scope_store`. One more edge for step 3: `starting` could live in `saved_scope_store`.

Proved by adding `model` -> `remote` (fails as I/O) and `units` -> `model` (fails, `units` joins the cycle); both taken out.
