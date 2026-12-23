# 19: A Search that matches most lines makes a Live Log Space cost two to five times more

Status: done: 16 took most of it (related tests pass on `claude/integ-rebuild-13-20`, 2026-12-23; numbers in `../PRD.md`)

Measured (2026-12-23, `../rate_cost_probe.rs`), the largest cause is the Focus's lines, **ticket 16**; see "Profile" below.

Row Order Received, 1,000 lines/s, about 102,000 rows, the Search `api` found in every line:

| | CPU, ms per second |
|---|---|
| No Search, no Filter | 90 |
| Filter that lets 98 % of the rows through, no Search | 105 |
| Search, no Filter | 443-489 |
| The same Search with a Filter that hides INFO (first run) | 100-138 |

What the table says:
- Not the build: it appends (0.6 ms), apart from a few trims.
- Not the ruler's Views alone: the last case made about 5,300 a second, more than the 4,000 of the dear one.
- The cost goes away when a Filter leaves few rows for the Focus, so the Focus's lines (ticket 16) are the first suspect. But the Filter that lets 98 % through lists as many lines and is cheap, so listing them once per batch does not explain it: look at what only a Search adds (its two writes of `found` per batch, `search/actions.rs`, and so more runs of `list_lines`).

## Profile

A third run, sampled for 4 s in the "Search api" phase (CPU: 125 plain, 160 with the Filter, 359 with the Search):
- `list_lines` on the workers is the largest single piece: about 86 ms of every second, nearly all in `with_traces` → `BoundRows::continues`, asked for every listed row. That is a bit under half of the rise from the Filter case.
- Reading the file again after a trim (ticket 13): about 45 ms a second in this window.
- The rest is spread thin; no other single cause stands out.
- The UI thread did little of this work. It did wait for a lock: ticket 20.

Not known: why the Filter case, which lists nearly as many lines, stays cheap. The likely reason is fewer runs per batch; count the runs first.

**Do:** fix 16, then measure again. Close this if the difference is gone.

**Done when:** a Search with many Matches costs near what the Filter case does.
