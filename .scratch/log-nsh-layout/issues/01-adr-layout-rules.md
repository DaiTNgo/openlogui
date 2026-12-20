# 01: ADR: layout rules and the area map

**Type:** task
**Status:** resolved
**Blocked by:** —

## What to build

- `docs/adr/00NN-log-nsh-layout.md` from `design.md`: the layers (§1), folder kinds (§2), file roles (§3), rules R1–R10 (§4) and the placement order (§5), Status Accepted. The folder-by-folder map (§6) stays in `design.md`, linked.
- Check the map against `CONTEXT.md` terms once; a folder name not in `CONTEXT.md` (`kit`, `app`, `diagnostics`) is named in the ADR as a code-only word.
- `crates/log_nsh/README.md`: a "Where a file goes" section (5 lines) pointing at the ADR.
- Point `project-organization/issues/04` and `maintainability/issues/04` here (already done in Comments).

- [x] ADR written: `docs/adr/0048-log-nsh-is-vertical-slices-in-a-layered-modular-monolith.md` (there is no ADR index file yet; maintainability 08 adds it)
- [x] README section written (`crates/log_nsh/README.md`, "Where a file goes")

## Answer

ADR 0048 accepted 2026-12-21: "log_nsh is vertical slices in a layered modular monolith". Not committed.
