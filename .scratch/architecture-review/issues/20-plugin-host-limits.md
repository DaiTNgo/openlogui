# 20: Plugin host: memory limit per memory, double compile, disk read in render

**Type:** task

**Status:** needs-triage

**Blocked by:** None

## Problem

- `memory_growing` checks `desired > MEMORY_LIMIT` per linear memory (`log_core/src/plugin/host.rs:118-130`); a component with N memories can reach N × 64 MB.
- `plugins::load` compiles outside the lock (`log_nsh/src/plugins.rs:42-59`); two readers can compile the same plugin twice.
- `plugins::store().list()` runs inside a `dynamic` on every tick (`plugins_ui.rs:483-489`); Install unzips synchronously on confirm (`plugins_ui.rs:252`).

## What to build

- Sum memory across a store's memories.
- A per-name once-cell for compiled components.
- List plugins in `blocking`, cache in a signal; unzip in `blocking` with progress.

- [ ] Limit holds per store
- [ ] Each plugin compiled once
- [ ] No disk I/O in render
