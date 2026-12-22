# 08: `ViewRows::row_of` is a linear scan called in loops

**Type:** task

**Status:** needs-triage

**Blocked by:** None

## Problem

`log_core/src/index/view_rows.rs:109-116`: for a Log Space, `row_of` is `rows.iter().position(..)`. Callers loop over it: `log_nsh/src/space.rs:1584` (once per continuation line), `:1566` (`timed_row`), `log_nsh/src/live/held.rs:2569` (once per Break), `log_nsh/src/kept_bookmarks.rs:134` (once per Bookmark). That is O(K·N): with 100M merged rows, restoring bookmarks or Breaks takes seconds.

## What to build

Rows keep each file's line order, so the inverse can be a binary search: per file, keep sampled checkpoints (row, line) every N rows, or build a `Vec<u32>` per file lazily on first use. Add a bench next to `par.rs`'s.

- [ ] `row_of` is O(log N) (or O(1) after a lazy build) for a Log Space
- [ ] Restoring 1,000 Bookmarks on a 10M-row Space is under 50 ms
