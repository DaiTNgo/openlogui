# 10: count over time leaves out stretches without naming them

**Type:** AFK. **Status:** done, in local main (2026-12-25). **Blocked by:** None.

`count` keeps the groups with most rows (20 by default), then lists the kept ones by time (`Counter::finish`, `crates/log_core/src/row_count.rs`). For a stretch of time this drops the quiet stretches from the middle of the list.

Seen on `logs/big-1m.log`, ERROR rows `by: ["1h"]`: 24 hours have errors, 20 are listed. 01:00, 04:00, 14:00 and 23:00 are missing, and only the last line, `(other: 4 groups) 730`, hints at it. No `(gap: …)` line is written, since those hours are not empty. An agent can take 01:00 for an hour without errors, or miss when errors stopped.

## What to do

- [x] With a stretch of time alone and no `limit` given, every stretch is listed up to a higher number (suggested: 200).
- [x] Past that number or the `limit` given, the cut is said where it is: a line such as `(cut: 1 group, 198 rows)` between the two stretches, as `(gap: …)` is. The total of the cut rows stays right.
- [x] By time and a column (`["1h", "module"]`), the same cut lines are given. Same log: 20 groups shown, 148 in "other".
- [x] Counting by columns only is as it is today: most rows first, then "other".

**Done when:** tests in `row_count.rs` cover a cut in the middle, at the start and at the end, beside a gap, and with a column; the rows of all lines add up to the total.

## Comments

**2026-12-25:** coded on `worktree-agent-a900e066144e390f0` (`88f6f0dc`; the text of `limit` in `d809bb72` on `worktree-agent-a6918636edf9065a8`), tests written, nothing compiled or run yet, not merged. The boxes stay open until the tests pass. The cut line is `(cut: 1 group)` with its count in the rows column, so the lines add up. A list by time has no "other" line any more.

**2026-12-25, later:** merged with the other tickets on `claude/mcp-tickets` (`de4f2378`); the related tests pass there without a fix. On `logs/big-1m.log` the answers were tried by hand and look right; the counts by hour and by level equal `awk` and `uniq -c`.
