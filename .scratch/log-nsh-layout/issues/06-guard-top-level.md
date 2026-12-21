# 06: Guard: nothing new at the top of `src/`

**Type:** task
**Status:** resolved
**Blocked by:** 03

## What to build

- `scripts/check_layout.sh`: fails if `crates/log_nsh/src/` has a `.rs` file other than `lib.rs`/`main.rs`, or a file named `*_ui.rs` / `*_tab.rs` / `*_pane.rs`, or a non-`.rs` file under `src/`; `pub mod` inside a feature's `mod.rs`; `std::fs` outside `store.rs` files (R7); `crate::ws` imported by a feature's `state.rs` or by `kit/` (R1).
- Also runs `scripts/feature_graph.py` (ticket 08, R11) and `scripts/check_charters.py` (ticket 11, R14); fails on `utils`/`helpers`/`common`/`shared`/`misc` folders at any depth and on folders deeper than `feature/role/` (R13, R15).
- Run it next to `check_core_deps.sh` (same place they are called from, CI if any).
- One line in `AGENTS.md`: "A new `log_nsh` file goes into its area folder (ADR NNNN)".

- [x] Script passes on the branch and fails on a test file added at the top (checked with `foo_ui.rs`)
- [ ] Run next to `check_core_deps.sh` in CI (no CI file here; the guard is cheap, no cargo)
- [ ] `pub mod` in feature `mod.rs` and `std::fs` outside `store.rs` fail (report-only until tickets 05 / 07)

## Comments

`scripts/check_layout.sh` (branch `layout-guards`, after `layout-03`) ticks all checks except the two report-only ones. Output today: 16 feature `mod.rs` files declare `pub mod` (ticket 05); 42 files outside `store.rs` use `std::fs` (R7). Known suffix files listed in `scripts/layout_allowlist.txt`: `devices/adb_server_ui.rs`, `devices/adb_tab.rs`, `live/logcat_advanced_ui.rs`, `live/terminal_ui.rs`. No top-level strays, no non-`.rs` files, no `utils`-like folders, no folder deeper than `feature/role/`. `AGENTS.md` has the Layout line. `crate::ws` from `state.rs` is checked by `feature_graph.py`.

### Comment: review of `layout-review-fixes` (2026-12-21)

`check_layout.sh` also flags `*_cmds.rs` and `*_store.rs` (R10). The two report-only checks (`pub mod`, `std::fs`) still report: ticket 22 makes them fail.
