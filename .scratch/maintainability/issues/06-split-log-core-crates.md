# 06: Split `log_core` into a pure crate and an I/O crate

**Type:** research

**Status:** needs-triage

**Blocked by:** 05

## Question

`log_core` holds both the pure log engine (Line Index, parsers, Filter, Search, Scope, Highlight, row sets) and the I/O to devices (SSH/SFTP with `russh` and `keyring`, ADB, Chrome DevTools over WebSocket, Live sources, Terminal, archives). `tokio` is used only by `adb cdp live remote terminal`. Is splitting it into, say, `log_engine` (pure, no tokio) and `log_io` (devices and live) worth it?

## To find out

1. After 05, the module graph: can the split follow the folder line with no cycle?
2. Gain: compile time of the pure crate's tests alone vs today's `log_core` tests (measure with a test binary of a pure module, e.g. `--test row_order_build`, cold and warm; do not run `cargo build`). Does `log_nsh` relink less on an engine-only change?
3. Cost: public paths used by `log_nsh` (count `log_core::` imports per module), the two Cargo workspaces (root lists `log_core` as a member; `log_nsh` has its own), `scripts/check_core_deps.sh`, CI.
4. Alternative: cargo features in one crate (`io` feature off for engine tests). Which gives most of the gain for less churn?

## Answer to give

Under `## Answer`: split / features / not now, with measured numbers, and if yes the follow-up tickets in order.
