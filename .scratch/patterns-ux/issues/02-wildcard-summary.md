# 02: Each wildcard has a name, a kind and its number of values

**What to build:** `log_core::pattern::values` says, for each wildcard, what the details need: its name, whether it is varied, the same or different on every line, how many values it has, and the value of the first line read. `patterns.values` returns them too.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [x] `SlotValues` gains the number of distinct values, the first value read, and a kind: Varied, Same, Different
- [x] Same: one distinct value. Different: as many values as lines, and at least 2 lines. Varied: the rest
- [x] A pattern with one line is all Same
- [x] When only the first 100 000 lines were read, the kind and the numbers are about those lines, and "from the first … of … lines" still says so
- [x] The name is a pure function of the template, by the table in the PRD; no lines are read for it
- [x] Names tested: `user=∅`, `order=#∅`, `retry ∅/∅ after ∅`, `∅ ERROR ∅ POST ∅ ∅ in ∅`, a pattern that is only `∅`
- [x] A function gives the order of the groups (Varied, Same, Different) and keeps the wildcard numbers of the text
- [x] `patterns.values` gains `name`, `kind`, `distinct` and `first`; what it returns today does not change

## Comments

2026-12-24. `ValueTally::finish` already has every distinct value before it keeps 10 (`TOP`), so the count costs nothing more.

2026-12-24. Implemented: `log_core::pattern::slots` (`ValueKind`, `slot_names`, `group_order`) and `SlotValues::{distinct, first, kind}`. The tests were not run (parallel agents: code only).

2026-12-25. Merged into `claude/patterns-ux`; the related tests pass there (log_nsh lib and views, log_core pattern). Looked at in the app: the details beside the list, a log with and one without times and levels, light theme only. Boxes still open were not checked.
