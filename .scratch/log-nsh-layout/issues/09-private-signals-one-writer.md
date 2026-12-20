# 09: Signals private to their feature (R3 checked by the compiler)

**Type:** task
**Status:** needs-triage
**Blocked by:** 05 (per-feature `state.rs`)
**Related:** maintainability 03 (`Ws` split)

## Problem

R3 says only a feature's `actions.rs` writes its signals, but `Ws` fields are `pub`: any screen anywhere can `.set()` them. A newcomer who does not know R3 breaks it and nothing tells them. Same for the line between `actions.rs` and `model.rs`: logic drifts into actions and screens because moving it to `log_core` means another crate.

## What to build

- Each `<Area>State` keeps its signals `pub(super)` (visible to its own folder only) and exposes read accessors (`ReadSignal` / `Memo` or `fn query(&self) -> …`) for other folders.
- `Ws` holds the states; its own fields are not `pub` beyond `ws/`, only the state handles are.
- Rule written in ADR 0048 under R3 / R8, in one checkable sentence: "what can be tested without a `Ws` does not live in `actions.rs` or a screen". One example pair (before/after) in the add-a-feature guide (ticket 07).

- [ ] A `.set()` on another feature's signal is a build error
- [ ] Guide has the model-vs-actions example
