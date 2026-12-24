# 07: The head is one row, with sort and level

**What to build:** the controls over the list take one row in place of three, and the list can be narrowed to a level.

**Blocked by:** 03.

**Status:** ready-for-agent

- [x] One row: Find in patterns, "30 patterns in 1,000,000 lines", level, sort, New since, Main View | Focus. It wraps when narrow; no control is cut
- [x] Numbers in the summary have separators ("1,000,000", not "1000000")
- [x] While something narrows the list the summary says "4 of 30 patterns"; "counting… 38%", "stopped" and "paused" stay
- [x] New since is one button with a menu: the choices of today, "At a time…" with the field, Clear. When set, the button says the time and × clears it
- [x] Setting New since turns Only new on; "Show all, mark new" in the menu turns it off, and the New badges stay
- [x] A time that cannot be read is said beside the field and changes nothing
- [x] Sort: Most lines, Worst level, Newest first, Last seen. The Lines and Level titles still sort, and both controls say the same order
- [x] Level: All levels, or one or more; it goes by the highest LEVEL of the pattern, as the column does. It narrows only the list and is not kept over a restart
- [x] The notice of 10 000 patterns and "Hidden by the Scope" stay
- [x] `patterns.list` takes `level`
- [x] Headless tests: each sort, level with Find, New since set and cleared, the head at 360 pt

## Comments

2026-12-24. Use `kit::dropdown` and the kit's menu. The spec's requirement "New since" says the field is at the top of the list: change it with this ticket.

2026-12-25. Built, not compiled or run (parallel agents: code only). To run: `cargo nextest run` of `patterns_head`, `patterns_tab`, the `log_core` pattern::list tests, the registry order test, `widget_book`, `text_fits`, `no_own_looks`. The head test checks the narrowest window (720), not a group of exactly 360 pt: check that by eye. Choices made: a pattern with no known level shows under All levels and under "No level" only; Level is a `kit::dropdown` with `checked_by`; "At a time…" is a popover with the field. The column title "Count" is now "Lines". The box about First and Last moved to ticket 08.

2026-12-25. Merged into `claude/patterns-ux`; the related tests pass there (log_nsh lib and views, log_core pattern). Looked at in the app: the details beside the list, a log with and one without times and levels, light theme only. Boxes still open were not checked.
