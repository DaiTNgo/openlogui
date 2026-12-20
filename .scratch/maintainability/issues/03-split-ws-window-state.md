# 03: Split the `Ws` window state by feature

**Type:** research (the answer is a design note and follow-up tickets)

**Status:** needs-triage

**Blocked by:** 02 (so the test layout is settled first)

## Question

`crates/log_nsh/src/state.rs` defines `Ws`, "every signal of the window in one `Copy` handle": about 86 fields, read by 128 files. Every feature adds fields to it, so every feature branch edits `state.rs` (merge conflicts), and no part of the UI states which slice of the state it needs. How should `Ws` be split so that a feature owns its own state and the rest of the app sees a small interface?

## To find out

1. Group the fields of `Ws` by feature (Log Spaces and tabs, picker, Focus, Search, Filter/Highlight, Devices, Live, Terminal, Bottom View, toasts/undo, settings). Which fields are read by more than one feature, and by which?
2. Which of the `state.rs` actions (open, show, Go to time, status note) belong with a feature module instead?
3. Options to compare (use the vocabulary of the `codebase-design` skill: depth, seam, interface):
   - A: `Ws` keeps one field per feature, each a `Copy` handle of its own (`ws.search`, `ws.devices`…).
   - B: features take only their slice (`fn view(search: SearchState, spaces: SpacesState)`), `Ws` stays only at the top.
   - C: leave `Ws` as it is and only move actions out.
4. Cost of each: how many call sites change, can it be done one feature at a time with the app working after each step, any effect on nsh reactivity (signals read inside a slice still tracked)?

## Answer to give

A note under `## Answer`: the chosen option with its reason, the field → feature table, the order of features to move (smallest first), and one follow-up ticket per step.
