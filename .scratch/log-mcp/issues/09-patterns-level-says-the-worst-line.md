# 09: patterns: the level column is taken for the level of every row

**Type:** AFK. **Status:** done, in local main (2026-12-25). **Blocked by:** None.

`patterns` gives one `level` beside `count`: the highest level among the pattern's lines (`ClusterStats::level`, `crates/log_core/src/pattern/table.rs`). Neither the header nor the description says so.

Seen on `logs/big-1m.log` opened with no template: `0  140155  ERROR  …  api.gateway ∅ ∅ ∅ in ∅`. Only 400 of those lines are ERROR (counted with `grep`), and the whole log has 5,139. An agent reads "140,155 errors".

The level also comes from the table of the whole log, not from the rows picked (`list::items` takes `s.level` from `table.stats`, while `count` is from the recount). So `where` can leave the ERROR lines out and the pattern still says ERROR. Seen on the same log, with a template and `where: {level: {show: ["INFO"]}}`: `2  41007  ERROR  …  POST ∅ ∅ in ∅`, where all 41,007 rows are INFO.

## What to do

- [x] The answer says how many of the counted rows have the highest level, such as `ERROR 400`; when all have it, the level alone.
- [x] Both numbers are of the rows picked by `where` and the time range.
- [x] `sort: level` still puts the worst first, by the level shown.
- [x] The tab in the app and its `patterns.list` keep what they give, unless the count is wanted there too: that is another ticket.

**Done when:** `crates/log_mcp/tests/patterns.rs` covers a pattern of mixed levels, one of a single level, and a `where` that leaves the worst lines out.

## Comments

**2026-12-25:** coded on `worktree-agent-a954edc260f9d6d84` (`0d4484ed`), tests written, nothing compiled or run yet, not merged. The boxes stay open until the tests pass. The column's header is now `highest level (its rows, if not all)`.

**2026-12-25, later:** merged with the other tickets on `claude/mcp-tickets` (`de4f2378`); the related tests pass there without a fix. Tried on `logs/big-1m.log` too.
