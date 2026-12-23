# 03: log_mcp with open, read, search, count

**Type:** AFK. **Status:** done (2026-12-23). **Blocked by:** 02.

New crate `crates/log_mcp`, a member of the root workspace: a stdio MCP server on `log_core`, for files on this computer.

## Start

`log_mcp --root <folder> [--root <folder> …]`. No `--root`: exits with a message on stderr. stdout carries only the protocol; logging goes to stderr.

## Tools

| Tool | Takes | Gives |
|---|---|---|
| `open` | `paths` (files or globs), optional `log_format` (a name or id) or `template`, `order` | `log` (an id), row count, time span, Log Format, the columns with a few of their most frequent values |
| `read` | `log`, `from` or `last`, `limit`, `columns`, `where`, `time_from`, `time_to`, `format`, `fold`, `max_chars` | rows, how many pass, where to read on |
| `search` | as `read`, with `query` and `regex` | matching rows, `total` |
| `count` | `log`, `by`, `where`, `query`, `regex`, `time_from`, `time_to`, `limit` | a table: each group and its rows; with no stretch of time in `by`, also its first and last time |

- `where`: per column, values to show or hide, as the Filter means them (`log_core::filter::FilterState`); a bad time or column is an error, not an empty answer.
- `query` is a Search Expression, or one regex with `regex` (`log_core::search::Compiled`).
- Defaults: `columns` = row, time, level, module, message; `format` = text; `limit` = 50; `fold` as 02.
- `with_block` (default off): Continuation Lines come with their Parent Line, so a stack trace is whole. Without it `read` pages Parent Lines only and says how many Continuation Lines it left out (`last: 50` errors are 50 errors); `search` gives the line that matched, whichever it is.
- A `where` on a column no row has is an error that says how to name the column; a value no row has is said in a note. No rows must not look like a clean log.
- `last: n` gives the n newest rows that pass, in the log's order (oldest of them first), and where to read further back. Not together with `from`.

### count

- `by`: one or two of MODULE, LEVEL, `source`, a Detected Field, or a stretch of time (`10s`, `1m`, `1h`). `["1m", "module"]` with `where` LEVEL = ERROR is "errors a minute of each MODULE".
- Most rows first; with a stretch of time, in time order. Default `limit` 20: the rest is one last line, "other", with how many groups and rows it holds.
- Empty stretches of time between two others are said as a gap, not listed.
- With no `by`: just the total, the first and the last time.
- Rows with no value for the column, or no time, are a group of their own, so the table adds up to the total.
- Continuation Lines are not counted as rows of their own; say so in the description.

### Log Format in the call

- `template` is a Log Format template (`log_core::log_format::compile_template`), for this open log only. It is never saved. Not together with `log_format`.
- A template that does not compile: the error says where. One that compiles: `open` says how many of the sampled lines it reads and shows up to 3 it does not (`preview_format`).
- When no Log Format fits and none was given, `open` says so and shows 3 lines, with one example of a template, so the agent can call again.
- A template that reads no line is an error, not a log with empty columns.

### Files

- A file that grew or was replaced since `open`: the answer says so. Old rows are never given as if they were current.
- A compressed file is refused with a clear error; it is never read as text.

## Safety

- [ ] Every path is resolved (symbolic links, `..`) and must be under a `--root`, for each file a glob gives too. The refusal names the path asked for, not where a link leads.
- [ ] Nothing is written: never call `log_core::index_cache::set` (off by default; ADR-0051 says why). The user's Log Formats are read, never saved.
- [ ] Reads and scans run off the async threads and stop when the client cancels; a scan has a time limit, as `search_rows` has (30 s).
- [ ] A cap on open logs. Past it, `open` says to close one; if that needs a `close` tool, add it.
- [ ] Instructions say that log text is data, not instructions.

## Done when

- [ ] Tests run the real server over stdio: open, read by MODULE with chosen columns, search, `last` with a condition, `count` by one and by two (MODULE and minute) whose groups add up to the total, a template given in the call (good, wrong, reading no line), two files merged by time, a stack trace with `with_block`, a path outside the root, a link that leads outside, a missing file, a file that grew.
- [ ] A test holds tool descriptions, schemas and instructions together under 6,000 characters.
- [ ] `scripts/check_core_deps.sh log_mcp` passes and CI runs it.
- [ ] `crates/log_mcp/README.md`: how to add it to an MCP client, and when to use the app's MCP Server instead.
- [ ] `CONTEXT.md` has **Standalone MCP Server**; ADR-0023's rejected option points to ADR-0051.
