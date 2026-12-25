# 04: Each feature's Commands back in its `cmds.rs`; a View's signals written by their owner

**Type:** task

**Status:** needs-triage

**Blocked by:** the merge of `claude/coding-guides` and `claude/flood-interactions` (both change `view/`)

## Problem

`view/cmds.rs` (1,229 lines) holds the Commands of Scope, Search, Filter, Bookmarks, Markers, Highlight Rules and Focus Tabs next to Columns and Navigate, which are the view's own. ADR 0048 gives each feature its `cmds.rs` and R4 forbids a catch-all; `filter/`, `highlight/` have no `cmds.rs` at all. Changing how the Filter works means editing `view/`.

The reason is written in the file: a feature may not `use` the View above it, and `TabView` is defined in `view/tab_view.rs`. But R13 already lists `TabView` under `ws/`; `ws/mod.rs` only re-exports it from `view`, which also hides those edges from `feature_graph.py`.

The same place breaks R3 (one writer per signal): `TabView`'s fields are open `Signal`s, so `view/cmds.rs` writes the Filter's and Search's state directly (`:95, :103, :188, :217, :241, :258, :261, :278`), and so does `mcp/view_testing.rs` (5 writes). The compiler cannot stop it, unlike for the window's own signals.

## What to build

1. Move the type `TabView` (and `ViewRuns`) to `ws/tab_view.rs` as R13 says, and add that file to `COMPOSITION` in `scripts/feature_graph.py`: it names features' types by design, like `Ws`. What acts on it stays in `view/`.
2. `Ctx::tab_view()` looks the View up through `view::actions::user_view`. Pass that lookup down, or build the user's View in `ws/` from the features' `mirror()`; choose the one that adds no hook or global (`log-nsh-layout/order.md`, Forbidden).
3. Move each block: Search → `search/`, Filter → `filter/`, Bookmarks and Markers → `marks/`, Highlight Rules → `highlight/` (with the rule fns of `view/agent_groups.rs`), Focus Tabs → `focus/`. Scope calls `live::scope`, which sits above `filter`: it goes to `live/`. `columns_now` goes to `filter/`.
4. Setters for a View's Search and Filter state in `search/` and `filter/`, used by both the UI and Commands; then the fields become `ReadSignal`.

Ids, titles and the order of the palette do not change (`tests/registry_order.txt`).

- [ ] `view/cmds.rs` has only Columns and Navigate
- [ ] Outside `filter/` and `search/`, `.set()` on a View's Filter or Search does not compile
- [ ] `check_layout.sh` ok, `registry_order.txt` unchanged
