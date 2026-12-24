# 01: The order of the list is the order it says

**What to build:** the rows are in the order of the sort that is marked. When they are not (the pointer holds the order), the list says so.

In the user's screenshots Level is marked as the sort, the Level column is empty on every row, and the counts read 2,585 · 61,672 · 61,716 · 61,928 · 122,390 · 61,628. With no levels, `list::arrange` sorts by count, so 122,390 should be first. "Re-sort" is not in sight either.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [ ] A failing test first. If it cannot be made to fail, write here what was tried and change no code
- [ ] Try: a sort chosen while the Scan is still running, with the pointer over the list, then the Scan ends (`held`, `resort`, `stale` in `patterns.rs`, `list::hold`)
- [ ] Try: an OTLP JSON Lines file whose lines get their level after the Scan read them (rows grouped ERROR, INFO, DEBUG while `level_text` is empty)
- [ ] After the fix the rows are in the marked order, or "Re-sort" is in sight
- [ ] The Level column and the Level sort read the same value

## Comments

2026-12-24. Found in the screenshots only: not reproduced, cause unknown. The holding of the order under the pointer is wanted for a Live Log Space (spec "Giữ thứ tự khi đang trỏ") and stays.
