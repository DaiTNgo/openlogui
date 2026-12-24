# 07: The head is one row, with sort and level

**What to build:** the controls over the list take one row in place of three, and the list can be narrowed to a level.

**Blocked by:** 03.

**Status:** ready-for-agent

- [ ] One row: Find in patterns, "30 patterns in 1,000,000 lines", level, sort, New since, Main View | Focus. It wraps when narrow; no control is cut
- [ ] Numbers in the summary have separators ("1,000,000", not "1000000")
- [ ] While something narrows the list the summary says "4 of 30 patterns"; "counting… 38%", "stopped" and "paused" stay
- [ ] New since is one button with a menu: the choices of today, "At a time…" with the field, Clear. When set, the button says the time and × clears it
- [ ] Setting New since turns Only new on; "Show all, mark new" in the menu turns it off, and the New badges stay
- [ ] A time that cannot be read is said beside the field and changes nothing
- [ ] Sort: Most lines, Worst level, Newest first, Last seen. The Lines and Level titles still sort, and both controls say the same order
- [ ] Level: All levels, or one or more; it goes by the highest LEVEL of the pattern, as the column does. It narrows only the list and is not kept over a restart
- [ ] First and Last leave the list while the details are beside it and below 660 pt
- [ ] The notice of 10 000 patterns and "Hidden by the Scope" stay
- [ ] `patterns.list` takes `level`
- [ ] Headless tests: each sort, level with Find, New since set and cleared, the head at 360 pt

## Comments

2026-12-24. Use `kit::dropdown` and the kit's menu. The spec's requirement "New since" says the field is at the top of the list: change it with this ticket.
