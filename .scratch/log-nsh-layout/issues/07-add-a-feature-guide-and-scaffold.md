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

- [ ] A new feature added by following only the guide builds and shows its command in ⌘K
- [ ] Scaffold output passes the guard script (ticket 06)
