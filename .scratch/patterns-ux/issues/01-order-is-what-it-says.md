# 01: The order of the list is the order it says

**What to build:** the rows are in the order of the sort that is marked. When they are not (the pointer holds the order), the list says so.

In the user's screenshots Level is marked as the sort, the Level column is empty on every row, and the counts read 2,585 · 61,672 · 61,716 · 61,928 · 122,390 · 61,628. With no levels, `list::arrange` sorts by count, so 122,390 should be first. "Re-sort" is not in sight either.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [ ] A failing test first. If it cannot be made to fail, write here what was tried and change no code
- [ ] Try: a sort chosen while the Scan is still running, with the pointer over the list, then the Scan ends (`held`, `resort`, `stale` in `patterns.rs`, `list::hold`)
- [ ] Try: an OTLP JSON Lines file whose lines get their level after the Scan read them (rows grouped ERROR, INFO, DEBUG while `level_text` is empty)
- [ ] After the fix the rows are in the marked order, or "Re-sort" is in sight
- [x] The Level column and the Level sort read the same value (by reading; no code change needed)

## Comments

2026-12-24. Found in the screenshots only: not reproduced, cause unknown. The holding of the order under the pointer is wanted for a Live Log Space (spec "Giữ thứ tự khi đang trỏ") and stays.

2026-12-25. Traced by reading. Tests written, not run.

**One defect proven: "Re-sort" was under the list.** `table_view` added the chip before the `scroll()` that holds the list. NSH orders siblings by `zIndex`, then sticky, then tree order (`Node::stack_rank`, nsh-core 0.11.0 `core/mod.rs`); `absolute` does not lift a view. So, with the pointer over the list and the counts then changing, `stale` was true and the chip was made, but the rows were drawn over it and a press at its place reached the list. The chip is now the later sibling. Test: `tests/views/patterns_resort.rs` (the headless `press` fails on a covered view).

**Not proven: that this is what the screenshots show.** The order in them fits an order held from an earlier stage of the Scan (a sort chosen or the pointer entering while it ran: `resort` takes the ids of the partial snapshot, `list::hold` keeps them), which is the wanted behaviour, with the chip hidden behind row 0. That needs the pointer to have been over the list, which is not known. A chip under transparent rows would also still show partly; it is hidden whole only under a selected or hovered row with an opaque ground.

**Ruled out by reading:**
- The Level column and the Level sort differing: both read `Item.level` (`list::arrange`, `pattern_row`), from the one snapshot. `None` and `Unknown` both rank 0 and both write nothing.
- Levels coming after the Scan (OTLP): a level not in `ClusterStats` at `feed` is missing from column and sort alike, so it cannot group rows ERROR, INFO, DEBUG under a blank column.
- `stale` false while the shown order differs: `shown` differs from `fresh` only when the ids of `fresh` differ from `held`, which is what `stale` compares.

**Seen on the way, not changed (not this symptom):** if the pointer enters before the first snapshot, `resort` sets `held` to an empty list: "Re-sort" shows although the rows are sorted, and the order is not held until it is pressed.

2026-12-25, by the coordinator. `re_sort_is_over_the_list_and_takes_a_press` was run without the fix: it fails, "`id:patterns-resort` is covered". With the fix it passes, with `patterns_tab`, `patterns_hover` and `patterns_scope`. Still open: whether this is what the user's screenshots show.

2026-12-25. Merged into `claude/patterns-ux`; the related tests pass there (log_nsh lib and views, log_core pattern). Looked at in the app: the details beside the list, a log with and one without times and levels, light theme only. Boxes still open were not checked.
