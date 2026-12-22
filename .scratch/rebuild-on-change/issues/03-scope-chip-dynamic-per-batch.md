# 03: Scope chip is a `dynamic` made again on every batch

Status: needs-triage

crates/log_nsh/src/shell/status_bar.rs ~160 `scope_chip`: `let _ = w.file.get();` on purpose, so the "held outside" count updates. Each Live batch therefore runs `scope::chip(w, id)` (locks the Live space, sums `held_outside` over every file) and builds a whole new View tree, even when the text did not change.

**Do:** a `computed` for the chip's text/state only (it compares equal and stops there), and put `dynamic` over that. Better: have the pump publish `held_outside` into `w.live.info` only when it changed, and read that.
Same pattern to check: crates/log_nsh/src/view/bar.rs ~461 (`let _ = w.file.get()`), inspector/panel.rs ~74, shell/title.rs (reads `is_some` only, fine).
**Done when:** a batch that changes neither the count nor the Scope runs the chip's builder zero times (counter in a test).
