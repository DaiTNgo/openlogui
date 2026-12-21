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

- [x] Every folder of `crates/log_nsh/src` has a charter
- [x] Check passes on main and fails when two charters claim one term
- [ ] `filter_hl.rs` and `time_delta.rs` split or their single owner recorded

## Comments

Written with ticket 03 (branch `layout-03`): charters (`//!` three-line shape: term, Belongs here, Not here) in `mod.rs` of `kit`, `ws`, `shell`, `spaces`, `view`, `inspector`, `search`, `filter`, `highlight`, `marks`, `focus`, `otel`, `formats`, `files`, `terminal`, `settings`, `diagnostics`, `palette`, `live`, `mcp`, and the old `bottom`, `commands`, `compare`, `devices`. Each charter is one wrapped line per field, from design.md sections 4 and 6; the existing module docs follow after a blank `//!`.

Splits pending (files moved whole, not split):
- `filter_hl.rs` is `filter/compute.rs`; its paints part -> `highlight/paint.rs` (R12) is not done. The `highlight/` and `filter/` charters name this.
- `time_delta.rs` is `inspector/time_band.rs`; its arithmetic -> `log_core`, status-bar delta -> `view/` not done. The `inspector/` charter names this.
- `right_dock.rs` sits whole in `shell/`; the Filter panel part -> `filter/panel.rs` not done. `palette/cmds.rs` (old `more_cmds.rs`) must be dissolved into feature `cmds.rs`.

Not done here: `scripts/check_charters.py`; `ws/` charter lists R13's closed list but `ws/mod.rs` still holds all of `state.rs` (ticket 05).

`scripts/check_charters.py` built: three-line shape, every `→ \`folder\`` target exists (`log_core…` skipped), no CONTEXT term claimed by two charters unless exactly one claimant folder is named after the term (then a note: Bottom View, Device, Log Space, Main View, Search, Settings, Terminal are mentioned as prose by other charters). Passes on `layout-guards` (24 folders); failed when `Bookmarks` was added to `otel/`'s Belongs here. The `filter_hl.rs` / `time_delta.rs` split item stays open.
Branch `layout-05-cmds-r12`:
- `filter_hl.rs` R12 split done: `highlight/paint.rs` holds the paint types and helpers (`Paints`, `row_ground*`, `ROW_ALPHA*`, `rule_colors`, `tone`, `paint`, and the `Rule` re-exports). The Filter pass and the paint pass run in one `FilterHl` (shared `Latest`, commits, one start per View), so the pass stays in `filter/compute.rs` (owner: `filter/`); `highlight/` owns the paint it reads. `filter/compute.rs` re-exports the moved names, so callers did not change.
- `time_delta.rs` (`inspector/time_band.rs`) split done: `Span` (pure, only `format_duration`) -> `log_core::duration_fmt`; the Δt of a Line Selection and of a Bookmark card (`time_of`, `selection_span*`, `card_span`, `SCAN_NOW`) -> `view/delta.rs`; the Time band stays in `inspector/time_band.rs`. All of these need `Space`, so no arithmetic besides `Span` could go to core.
- `palette/cmds.rs` dissolved (see ticket 05); the `palette/`, `highlight/`, `inspector/`, `shell/` charters updated.
- Still pending: `right_dock.rs` Filter panel -> `filter/panel.rs`.
