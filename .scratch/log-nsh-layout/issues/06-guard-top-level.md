# 06: Guard: nothing new at the top of `src/`

**Type:** task
**Status:** needs-triage
**Blocked by:** 03

## What to build

- `scripts/check_layout.sh`: fails if `crates/log_nsh/src/` has a `.rs` file other than `lib.rs`/`main.rs`, or a file named `*_ui.rs` / `*_tab.rs` / `*_pane.rs`, or a non-`.rs` file under `src/`; `pub mod` inside a feature's `mod.rs`; `std::fs` outside `store.rs` files (R7); `crate::ws` imported by a feature's `state.rs` or by `kit/` (R1).
- Also runs `scripts/feature_graph.py` (ticket 08, R11) and `scripts/check_charters.py` (ticket 11, R14); fails on `utils`/`helpers`/`common`/`shared`/`misc` folders at any depth and on folders deeper than `feature/role/` (R13, R15).
- Run it next to `check_core_deps.sh` (same place they are called from, CI if any).
- One line in `AGENTS.md`: "A new `log_nsh` file goes into its area folder (ADR NNNN)".

- [ ] Script passes on main and fails on a test file added at the top
