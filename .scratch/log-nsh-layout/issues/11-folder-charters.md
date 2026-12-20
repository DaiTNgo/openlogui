# 11: A charter in every folder (R14) and the one-owner check

**Type:** task
**Status:** needs-triage
**Blocked by:** 03 (written while each folder is moved)
**Related:** ADR 0048 R12–R15; `design.md` §4 (ambiguous pairs), §6 (map)

## Problem

A folder that does not say what it is not gets files that fit elsewhere too. ADR 0048 asks every folder to carry a charter so a file has exactly one right place.

## What to build

- Each folder's `mod.rs` starts with a charter in its `//!` doc, fixed shape:
  ```
  //! <Feature> — <CONTEXT.md term(s)>
  //! Belongs here: …
  //! Not here: <thing> → `<folder>/`; …
  ```
  Written from `design.md` §6 and the ambiguous-pairs table in §4; `kit/`, `ws/`, `shell/` list R13's closed list verbatim.
- The files R12 splits: `filter_hl.rs` → `filter/compute.rs` + `highlight/paint.rs` (or one owner, recorded); `time_delta.rs` → `log_core` arithmetic + `view/` and `inspector/` screens.
- `scripts/check_charters.py` (stdlib), run by the guard (ticket 06): every folder has the three lines; no `CONTEXT.md` term appears under "Belongs here" of two folders; every folder named after "→" exists.

- [ ] Every folder of `crates/log_nsh/src` has a charter
- [ ] Check passes on main and fails when two charters claim one term
- [ ] `filter_hl.rs` and `time_delta.rs` split or their single owner recorded
