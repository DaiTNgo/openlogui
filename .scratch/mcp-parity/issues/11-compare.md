# 11: Compare page

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

`compare.new` returns `{compare: id}` but nothing reads the result; an agent cannot list Runs before `compare.new`.

- [ ] `compare.runs {space}`: the Runs to pick from (compare/picker.rs).
- [ ] Read: `compare.diff {compare, from?, limit}`: where the Runs part and each difference (rows of both sides), the current difference (compare/view.rs, compare/mod.rs). Every difference must come back (line-patterns decision: Compare shows every difference).
- [ ] `compare.update` ("New lines · Update", view.rs:201), `compare.open_line {side, row}` (:271), `compare.fold {…}` (:243/:311).
