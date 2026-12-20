# 07: "Add a feature" guide and scaffold

**Type:** task
**Status:** needs-triage
**Blocked by:** 03 (the guide's example needs the folders to exist)

## Problem

ADR 0048 says what goes inside a feature folder, but not the central files a new feature must also touch: `ws/mod.rs` (its state in `Ws`), `ws::Undo` (a variant), `Page` / `Panel` (if it has a page or panel), `shell/registry.rs` (commands, pages, panels, Bottom View groups, Settings pages). A newcomer finds them only by reading a whole feature. They are also the files parallel branches conflict on.

## What to build

- `docs/agents/add-a-feature.md`: the steps in order, each with the file and a 3-line snippet; one worked example end to end (a small real feature, e.g. `otel/` or `focus/`), from the `CONTEXT.md` term to the test command.
- `scripts/new_feature.sh <name>` (or an `xtask`): writes `mod.rs`, `state.rs`, `actions.rs`, `cmds.rs` with the doc header and prints the registry lines to add (it does not edit shared files, so it never conflicts).
- Registry entries kept one per line, sorted by feature, so two branches adding features merge cleanly.
- `AGENTS.md` and the log_nsh README "Where a file goes" link the guide.

- [x] A new feature added by following only the guide builds and shows its command in ⌘K
- [x] Scaffold output passes the guard script (ticket 06)

## Comments

Branch `layout-07`. Guide `docs/agents/add-a-feature.md` (10 steps with file:line pointers, Compare as the worked example, Undo from `commands/undo.rs`, registry from `marks/cmds.rs`, and the R3/R8 model-vs-actions pair from ticket 09); `scripts/new_feature.sh <name>` writes `mod/state/actions/cmds.rs`, refuses an existing folder, edits no shared file and prints the lines for `lib.rs`, `ws/mod.rs`, `shell/registry.rs`. Linked from `AGENTS.md` and the README "Where a file goes". Tested without cargo: scaffold for a temp name passes `check_layout.sh` and `check_charters.py`; temp folder deleted.

The box "builds and shows in ⌘K" stays open: **not compiled** (no cargo, per AGENTS.md); the skeletons copy the real patterns (`Compares`, `Command::window`) but have not been through rustc. Found on the way: Compare's three commands are still in `palette::builtin` (`palette/mod.rs:341`), not in `shell/registry.rs`.

### Comment: scaffold compiled (review 2026-12-21)

`new_feature.sh` now writes private `mod actions; pub(crate) mod cmds; mod state;` with `pub(crate) use actions::*; pub use state::*;`, as the real features do. Tested: `scaffold_tmp` generated, its three lines wired by hand (`lib.rs`, `Ws` field and `Ws::new`, `shell/registry.rs`), `cargo test -p log_nsh --lib scaffold_tmp` compiled and a test that looks for `scaffold_tmp.toggle` in `shell::registry::all()` passed; the temp folder and lines were removed, nothing committed. Found: the guard reports a new cycle member and `ws imports scaffold_tmp` for any new feature with a `Ws` field, because the `cycle:` and `layer: ws->*` allowlist lines name the folders; until ticket 22 (handles in `ws/`) and 08's cycle work land, a new feature adds its name to the `cycle:` line.
