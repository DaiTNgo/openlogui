# 10: Feature → test binary map, and a glossary per folder

**Type:** task
**Status:** needs-triage
**Blocked by:** 03
**Related:** maintainability 08 (CONTEXT.md split, ADR index)

## Problem

- R9 puts integration tests in `tests/<binary>/<feature>_*.rs`, but there are 6 binaries (`views`, `devices_files`, `live`, `terminal_commands`, `mcp_otel`, `perf`) and no table says which feature belongs to which. `AGENTS.md` forbids `cargo build` and asks for related tests only, so a newcomer does not know which command proves a change.
- Placement step 4 ("which `CONTEXT.md` term?") needs a 127 KB file read first; near terms (Scope / Filter, Focus Tab / Bottom View, Log Space / File View) send code to the wrong folder.

## What to build

- In `crates/log_nsh/README.md` (Tests): table feature folder → test binary → command (`cargo test --test views <filter>`), plus where a new test file of a new feature goes.
- `CONTEXT.md` split so each feature folder has its glossary section reachable in one click: either `docs/context/<area>.md` with `CONTEXT.md` as index (maintainability 08), or each folder's `mod.rs` doc lists its terms with a link. Pick one in maintainability 08; this ticket only needs the link from each folder.
- A short "terms people mix up" list at the top of the index (Scope vs Filter, Focus Tab vs Bottom View, Log Space vs File View, Device vs Server).

- [x] Every feature folder appears in the test map
- [x] Every feature folder links its glossary terms

## Comment

Test map and glossary-link tables are in `crates/log_nsh/README.md` (Tests), chosen over `mod.rs` links to avoid conflicts with the parallel file moves; links go to CONTEXT.md section anchors because terms are not headings. "Terms people mix up" added at the top of `CONTEXT.md`. Folder-to-file matches are by name and `use`; not compiled or run. Maintainability 08 may re-point the anchors when CONTEXT.md is split.
