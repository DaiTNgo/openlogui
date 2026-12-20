# 04: `lib.rs` as a map; tests on the new paths

**Type:** task
**Status:** needs-triage
**Blocked by:** 03

## What to build

- `lib.rs`: the `mod` lines grouped by area in map order; `pub` only for what tests or `main.rs` use.
- Crate doc rewritten as a short map (one line per folder) instead of the first-port story ("Filter … not wired").
- Tests switched to the new paths (`log_nsh::view::testing`, `log_nsh::diagnostics::probe`, …); the transitional `pub use` lines removed.

- [ ] No `pub use` kept only for old paths
- [ ] Crate doc matches the folders
