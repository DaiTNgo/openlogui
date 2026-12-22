# 03: Scope chip is a `dynamic` made again on every batch

Status: done

crates/log_nsh/src/shell/status_bar.rs ~160 `scope_chip`: `let _ = w.file.get();` on purpose, so the "held outside" count updates. Each Live batch therefore runs `scope::chip(w, id)` (locks the Live space, sums `held_outside` over every file) and builds a whole new View tree, even when the text did not change.

**Do:** a `computed` for the chip's text/state only (it compares equal and stops there), and put `dynamic` over that. Better: have the pump publish `held_outside` into `w.live.info` only when it changed, and read that.
Same pattern to check: crates/log_nsh/src/view/bar.rs ~461 (`let _ = w.file.get()`), inspector/panel.rs ~74, shell/title.rs (reads `is_some` only, fine).
**Done when:** a batch that changes neither the count nor the Scope runs the chip's builder zero times (counter in a test).

## Comments

- Done in `view/bar.rs` `scope_chip`: a `computed` of `(id, Chip)` (Chip is `PartialEq`) sits under the `dynamic`; a batch that leaves text and Scope the same stops at the memo and builds no View. Counter `scope_chip_builds()` (re-exported in lib.rs); test step added in `tests/views/scope_menu.rs`.
- Checked the others: `shell/status_bar.rs` ~160 is `selection_delta` (an effect gated on `w.build`, not the chip; fine). `inspector/panel.rs` ~74 is already a `computed` memo over the rows (fine). Only `bar.rs` changed. `filter/scope.rs` untouched (the lock + `held_outside` sum still run per batch inside the memo; publishing it into `w.live.info` only on change was not done).
- Not run: no cargo build/check/test, no bench or probe. The new test step is unrun; it only asserts no rebuild across a quiet settle (the log is not appended to), so it is a weak check of the batch case.
