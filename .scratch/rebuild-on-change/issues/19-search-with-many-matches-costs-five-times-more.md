# 19: A Search that matches most lines makes a Live Log Space cost five times more

Status: needs-triage

Measured (2026-12-23, `../rate_cost_probe.rs`), **cause not known yet: profile first**.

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

Not known either: how much of it is on the UI thread and how much on workers.

**Do:** sample the probe in its "Search api" phase, name the cause here, then fix it or join this to 16.

**Done when:** a Search with many Matches costs near what the Filter case does.
