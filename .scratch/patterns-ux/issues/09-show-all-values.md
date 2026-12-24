# 09: Show all values of a wildcard

**What to build:** a Varied wildcard with more than 5 values has "Show all n" and lists them, so a rare value can be found and focused.

**Blocked by:** 03.

**Status:** ready-for-agent

- [ ] "Show all n" opens the list of that wildcard in the details, with a way back; the scroll position before it is kept
- [ ] At most 1,000 values, most frequent first; past that "+n more values"
- [ ] Find in values narrows it (contains, without case) over the values listed, and says when more are not listed
- [ ] The rows are those of the details: bar, count, share, press to focus, Copy value
- [ ] The list is virtual: 1,000 rows do not slow the scroll
- [ ] The values are not kept after the details close or show another pattern
- [ ] `patterns.values` gains an optional `limit`, 10 by default and at most 1,000
- [ ] Tests in `log_core` for the limit and the rest, headless for find and focus

## Comments

2026-12-24. `TOP` is 10 today and stays the default for agents.
