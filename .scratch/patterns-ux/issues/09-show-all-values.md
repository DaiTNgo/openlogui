# 09: Show all values of a wildcard

**What to build:** a Varied wildcard with more than 5 values has "Show all n" and lists them, so a rare value can be found and focused.

**Blocked by:** 03.

**Status:** ready-for-human

- [x] "Show all n" opens the list of that wildcard in the details, with a way back; the scroll position before it is kept
- [x] At most 1,000 values, most frequent first; past that "+n more values"
- [x] Find in values narrows it (contains, without case) over the values listed, and says when more are not listed
- [x] The rows are those of the details: bar, count, share, press to focus, Copy value
- [ ] The list is virtual: 1,000 rows do not slow the scroll
- [x] The values are not kept after the details close or show another pattern
- [x] `patterns.values` gains an optional `limit`, 10 by default and at most 1,000
- [ ] Tests in `log_core` for the limit and the rest, headless for find and focus

## Comments

2026-12-24. `TOP` is 10 today and stays the default for agents.

2026-12-25. Code written, nothing compiled or run. Open boxes need a run: the scroll of 1,000 rows (the list is `nsh_core::element::list`), and the tests (`log_core` `pattern::values`; `views` `patterns_all_values`, `patterns_details`, `registry_order`).

A second reading, not 1,000 values kept per wildcard. The details keep reading 10. Keeping 1,000 for every wildcard of every pattern chosen would hold, for a pattern with 30 wildcards of long values, tens of MB (each value is stored as its text and again in its `fix`) for a list that is rarely opened; it would also make `read_now` and its cache carry them. The list reads at most 100,000 lines again, in the background, keeps one wildcard's values and drops them when it closes. The price: a short "Reading the lines…", and in a Live Log Space its counts can be newer than those under it.

The details stay under the list, `invisible`, so their scroll is kept without being saved and put back.

2026-12-25. Merged into `claude/patterns-ux`; the related tests pass there (log_nsh lib and views, log_core pattern). Looked at in the app: the details beside the list, a log with and one without times and levels, light theme only. Boxes still open were not checked.
