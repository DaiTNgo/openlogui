# 01: CI gates: fmt, clippy, workspace lints

**Type:** task

**Status:** needs-triage

**Blocked by:** None. Related: `.scratch/nsh-platform-hardcodes/issues/11` (making the `nsh.yml` jobs blocking; ready-for-human).

## Problem

Nothing checks style or lints: no `rustfmt.toml`, no `[lints]` table in either `Cargo.toml`, no `cargo fmt --check` or `cargo clippy` step in `.github/workflows/`. `log_core` only has `#![warn(unreachable_pub)]` in `lib.rs`. With several agents working in parallel worktrees, formatting and lint noise lands in every merge.

## What to build

- A `[lints]` table (rust + clippy) in `crates/log_core/Cargo.toml` and `crates/log_nsh/Cargo.toml` (two workspaces, so not `[workspace.lints]` shared; keep the two tables the same).
- `rustfmt.toml` at the root (one style for both crates; `log_nsh` has its own workspace but rustfmt finds the root file).
- CI: `cargo fmt --check` for both crates (cheap, no build), and `cargo clippy --all-targets -- -D warnings` for `log_core` in `ci.yml`. For `log_nsh`, add clippy to the macOS job of `nsh.yml` once that job is blocking (ticket 11 above).
- Start with a small lint set that passes today (or fix what fails in the same PR); grow it later.

Note: running clippy locally compiles the crate. Per AGENTS.md do not run it here without the owner's OK; let CI run it.

- [ ] `cargo fmt --check` passes for both crates and runs in CI
- [ ] Both crates have the same `[lints]` table
- [ ] Clippy runs in CI for `log_core` with `-D warnings`
- [ ] Clippy for `log_nsh` added to the blocking nsh job (or noted as waiting on nsh-platform-hardcodes/11)
