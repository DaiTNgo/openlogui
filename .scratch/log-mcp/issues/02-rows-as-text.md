# 02: One row-to-text output in log_core

**Type:** AFK. **Status:** done (2026-12-23). **Blocked by:** 01.

`row_json` (`crates/log_nsh/src/mcp/rows.rs:197`) gives every cell of every row, about twice the characters of the line itself. Make one function in `log_core` that turns rows into output, for `log_mcp` (03) and the app's MCP Server (07).

## Input

- The rows, and `columns`: any of `row`, `time`, `level`, `module`, `message`, `source`, `line`, a Detected Field by name, or `raw` (the stored line). An unknown name is an error that lists the names there are.
- `format`: `text` or `json`.
- `max_chars`: the most characters of the whole answer.
- `fold`: `same` (default for `text`), `similar` or `off`. JSON is never folded.

## Text format

- First line: the column names. Then one line per row, cells split by a tab.
- A tab, line break or other control character inside a cell is escaped, so a log line cannot fake a row.
- A cell with no value is empty.
- A column whose value is the same in every row given (often `source`) is said once above the table and left out of it.

## Repeated rows

- `same`: rows one after the other that are equal in every chosen column but `row`, `line` and `time` come as one: the first row, then `×n` and the time of the last. Nothing but the times between is lost.
- `similar`: also rows whose MESSAGE is the same once numbers, ids and the like are masked (`log_core::pattern::mask`), the other columns being equal. The answer says that the values shown are the first row's.
- Only runs are folded, so the order stays. Repeats spread over the log are for `count` and `patterns`.
- A Parent Line with Continuation Lines is folded only with one whose whole block is equal.
- The answer says how many rows it stands for, and reading on starts after the last folded row.

## Rules

- A MESSAGE is never cut by default. If a caller asks for a cut, the row says how many characters are gone.
- `max_chars` stops between rows, never inside one, and the answer says how many rows are left and from where to read on. If the first row alone is over the limit, give that row whole.

## Done when

- [ ] Unit tests: chosen columns and their order, unknown column, tab and line break in a cell, empty cell, constant column, `max_chars` (also one oversized row), non-ASCII text.
- [ ] A test holds the size: for a fixed sample, `row,time,message` as text is smaller than the raw lines.
- [ ] Folding tests: a run of equal rows, a run broken by one other row, `similar` with different numbers, blocks with different stack traces kept apart, `off`, reading on after a folded run.
- [ ] JSON holds only the chosen columns.
