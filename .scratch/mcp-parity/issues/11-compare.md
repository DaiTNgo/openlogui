# 11: Compare page

**Type:** AFK. **Status:** done on a branch, not tested (2026-12-25). **Blocked by:** None.

`compare.new` returns `{compare: id}` but nothing reads the result; an agent cannot list Runs before `compare.new`.

- [x] `compare.runs {space}`: the Runs to pick from (compare/picker.rs).
- [x] Read: `compare.diff {compare, from?, limit}`: where the Runs part and each difference (rows of both sides), the current difference (compare/view.rs, compare/mod.rs). Every difference must come back (line-patterns decision: Compare shows every difference).
- [x] `compare.update` ("New lines · Update", view.rs:201), `compare.open_line {side, row}` (:271), `compare.fold {…}` (:243/:311).

## Comments

**2026-12-25:** Already there (`compare/cmds.rs`): runs, diff, update, open_line, fold. Added: `compare.diff` left out what the page paints yellow, equal lines with other values; it now counts them (`value_differences`) and gives them with `values: true`. `compare.update` read `compare` but did not declare it, so an agent's call naming a tab was refused. `compare.new` said its Runs could be left out, and refused that: its description now says they are needed. Test: `tests/terminal_commands/patterns_compare_commands.rs`.
