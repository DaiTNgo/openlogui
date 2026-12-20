# 02: An append batch costs time in the batch, not in the Matches

Status: wontfix

**Where:** the append branch of `start`, `crates/log_nsh/src/search.rs` (`(*prev_rows).clone()`, `union_with`, `optimize`); `RowSet`, `crates/log_core/src/row_set.rs`.

**Problem:** every append batch clones the whole Roaring bitmap of the Matches, unions the new hits in, and calls `optimize()` over every container. `found` still holds the old `Arc`, so `Arc::make_mut` would clone too. With a broad Search ("e" on a 5M-line Live Log Space) the set is millions of rows and a batch runs up to 10 times a second, off the UI thread but allocating and walking the set each time.

**What to build:** measure first (probe: 1M matches, 1k-row batches at 10/s, time and bytes allocated per batch). If it shows, options: keep the new matches as a small tail `RowSet` beside the Arc'd base and merge them only when the tail passes a size (the ruler and `partition_point` ask both), or optimize only the containers the batch touched.

- [ ] The probe's numbers in the ticket, before and after.
- [ ] `partition_point`, `get` and `iter` give the same answers as one merged set.

## Comments

Measured 2026-12-20 (same probe file, `matches_joined_by_each_batch`): a set of 1,500,000 matches (every third row), a batch of 1000 joined as the append does (clone, union, optimize): median 0.03 ms, worst 0.08 ms over 20 batches. Roaring copies its containers as memory, so the cost is not a problem at this size; the guess in this ticket did not hold. Reopen only if a probe with far more matches, or scattered ones, shows otherwise.
