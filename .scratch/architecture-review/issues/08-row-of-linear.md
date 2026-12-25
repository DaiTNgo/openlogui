# 08: `ViewRows::row_of` is a linear scan called in loops

**Type:** task

**Status:** code done worktree-agent-a4066211869de2f43, tests not run

**Blocked by:** None

## Problem

`log_core/src/index/view_rows.rs:109-116`: for a Log Space, `row_of` is `rows.iter().position(..)`. Callers loop over it: `log_nsh/src/space.rs:1584` (once per continuation line), `:1566` (`timed_row`), `log_nsh/src/live/held.rs:2569` (once per Break), `log_nsh/src/kept_bookmarks.rs:134` (once per Bookmark). That is O(K·N): with 100M merged rows, restoring bookmarks or Breaks takes seconds.

## What to build

Rows keep each file's line order, so the inverse can be a binary search: per file, keep sampled checkpoints (row, line) every N rows, or build a `Vec<u32>` per file lazily on first use. Add a bench next to `par.rs`'s.

- [ ] `row_of` is O(log N) (or O(1) after a lazy build) for a Log Space
- [ ] Restoring 1,000 Bookmarks on a 10M-row Space is under 50 ms

## Done

`log_core/src/index/view_rows.rs`: the merged rows (`MergedRows`) keep, per file and full chunk of 4,096 rows, the first and last line of the file there (`Places`). `row_of` finds the chunk by halves and looks only in it. Not a row number per line: 100M rows need about 1 MB per file, where the rows are 800 MB.

- Made at the first `row_of`, in one pass over the rows; a Log Space nobody asks costs nothing.
- A Live batch adds rows to a copy: the copy keeps what is known of the chunks it shares, and reads only the new ones. A trim at the front builds the rows again, so the pass is made again, at the first call.
- Rows need not be in line order (Received sorts a tick by time): the chunks that can hold the line are then a few that lie together, and all are looked in.
- `rows_of` (one pass for many lines) stays as it is.

Tests: `index::view_rows::tests` (`row_of_holds_as_rows_are_added_and_cut`, `row_of_in_a_loop_reads_the_rows_once`, `rows_of_finds_what_a_scan_for_each_line_finds`). Bench, not run: `par::bench::row_of_probe`.
