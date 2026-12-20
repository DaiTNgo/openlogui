# 04: `lib.rs` as a map; tests on the new paths

**Type:** task
**Status:** needs-triage
**Blocked by:** 03

## What to build

- `lib.rs`: the `mod` lines grouped by area in map order; `pub` only for what tests or `main.rs` use.
- Crate doc rewritten as a short map (one line per folder) instead of the first-port story ("Filter … not wired").
- Tests switched to the new paths (`log_nsh::view::testing`, `log_nsh::diagnostics::probe`, …); the transitional `pub use` lines removed.

- [x] No `pub use` kept only for old paths
- [x] Crate doc matches the folders

## Comments

Done on branch `layout-04` (from `layout-03`), no cargo run (compile not checked). One commit per folder of `src/` and one for `tests/` (new paths), one for `lib.rs`.

Method: a script read the shim lines of `lib.rs` (old name -> new path) and rewrote whole path segments only: `crate::<old>::` and `log_nsh::<old>::` everywhere (code, docs, tests), bare `use crate::<old>;` became `use crate::new::path as <old>;` when the last segment differs (so local names stay), `use crate::<old>::{self, ..}` got `self as <old>` likewise. No `use crate::{..}` groups exist. The re-exports of `log_core` (`device`, `live_sources`, `hl_template_store`, `saved_scope_store`, `archives`, `config_file`, `duration_fmt`) now point at `log_core::` directly.

`lib.rs`: doc is a map by layer (shell, features, ws, kit, log_core); `mod` lines in that order; `pub mod` only for `spaces view devices live files formats otel diagnostics mcp kit` (used by tests/`main.rs`), the rest private (`shell search filter highlight marks focus inspector bottom terminal commands compare settings palette ws`). `compare` was `pub mod` before: now private.

Kept: the inline `hl_template` module (not a path shim: it adds `SpaceHighlightsExt` on top of `log_core::hl_template`), now `pub(crate)`. Tests: `tests/two_phase_start.rs` uses `log_nsh::kit::{themes, tokens}`; `log_nsh::view_testing` is `log_nsh::view::testing`.

Risks: (1) `compare` going private may raise dead_code warnings for items that were `pub`-reachable; (2) a file that had `use crate::x::{self, ..}` next to a same-name child module (name clash, checked only for `mod.rs` top-level `use`); (3) doc links outside `//` lines are not rewritten; (4) submodules are still `pub`/`pub(crate)` as ticket 03 left them: privacy is ticket 05/09.
