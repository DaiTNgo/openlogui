# 03: Live rebuild after a user change runs on the UI thread under the space lock

**Type:** task

**Status:** needs-triage

**Blocked by:** None

## Problem

`tick_space(w, id, true)` (`log_nsh/src/live/mod.rs:1212-1219`) calls `g.prepare(..)` while holding `lock(&ls)`, on the UI thread. `held.rs:2422-2424` says prepare is "the slow part, which runs off the UI thread"; on this path it does not. With Received or File order, `Plan::build` re-sorts and repacks every held line (`held.rs:1570-1586`).

About 20 user actions take this path: rename, set_format, set_clock_offset, switch_row_order, remove_file, clear (`live/mod.rs:1708-2344`). While a worker's `pump` holds the same mutex, the UI thread also waits on `lock`. Result: the window freezes on big live spaces, worst on the WARP Cloud PC.

## What to build

- Send `first` through the same `blocking` path as the worker tick; keep showing the old build until the new one is taken in.
- If a first build must be synchronous for correctness (e.g. the space was just made and is empty), limit that case to an empty or tiny space.
- Measure before/after with the frame probe on a live space of ~1M held lines, Received order, changing the clock offset.

- [ ] No `prepare` on the UI thread for a non-empty space
- [ ] Frame time while changing order or offset on 1M lines stays under one frame budget
