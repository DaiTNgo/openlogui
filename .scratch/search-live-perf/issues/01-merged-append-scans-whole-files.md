# 01: Appending to a merged Space scans only the new rows

Status: done (not committed)

**Where:** `Space::scan_rows`, `crates/log_nsh/src/space.rs` (the "Merged multi-file space" branch, after the `span < 4_096` one).

**Problem:** For a Space of more than one file, a range of 4096 rows or more makes `scan_rows` run `scan_raw(0..len)` over every file, build a bitset of all matches, and only then look at `range`. Search's append (`search.rs`, `old_len..new_len`) calls it with the new rows only, so a catch-up batch (Live resumed, a Watch tab shown again, a burst while a scan ran) costs the size of all the files, not of the batch. `total_work` counts `file_total + span`, so the progress it reports also counts the whole files.

**What to build:** map `range` to the lines it covers in each file (`self.at(row)`), scan only those lines (as `scan_listed` does for the small case, in ranges rather than a `Vec<usize>` of rows), and drop the whole-file bitsets. Keep the whole-file pass only when `range` is the whole Space.

- [ ] A probe: two 1M-line files merged, then 10k lines appended to one; time `scan_rows(old_len..new_len)` before and after.
- [ ] Same rows as before for append and for a full range (test compares both).
- [ ] `on_progress` totals are the range's lines.

## Comments

Measured 2026-12-20 with `crates/log_nsh/tests/search_append_cost.rs` (release, M-series Mac, 2 files of 500k lines merged, Search "error", best of 5):

| rows scanned (the last N) | before | after |
|---|---|---|
| 4095 | 0.2 ms, 4095 lines read | 0.2 ms, 4095 lines read |
| 4096 | 4.0 ms, 1,000,000 lines read | 0.1 ms, 4096 lines read |
| 10,000 | 4.1 ms, 1,000,000 lines read | 0.3 ms, 10,000 lines read |
| 100,000 | 4.0 ms, 1,000,000 lines read | 0.9 ms, 100,000 lines read |
| all 1,000,000 | 4.3 ms | 5.2 ms (same lines; within noise of the first run) |

Rows found equal a full scan restricted to the range (asserted for four ranges). The time is small here because the files are hot in the page cache and local; it grows with the files' size, and with a Remote File each extra line is a read over SFTP. `space::` and `search::` unit tests pass.
