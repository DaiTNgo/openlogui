# 0044. A Focus Tab May List N Messages Of Context Around Each Hit, Taken From The Main View

_Status: draft (2026-12-19). Change `focus-context-lines`. Builds on ADR-0008 (Filter and Search narrow the Focus) and the draft ADR-0040 (the Scope narrows the Main View); does not change either._

## Context

A Focus Tab lists only the lines that pass Filter and Search (ADR-0008). Reading what led up to each hit means clicking it and reading the Main View, one hit at a time. `grep -C`, lnav's `z`/`Z`, Kibana's surrounding documents (±5) and Grafana's Show context all list the lines around every hit inside the narrowed list (research `log-debugging-user-behavior.md` §2.3, §6.2 #4). The user agreed to add it on 2026-12-19.

Three things had to be decided: what N counts, where the context lines may come from, and how they differ from hits.

## Decision

**Each Focus Tab has a context size N** (0, 1, 2, 3, 5, 10, 20; default 0, session only, copied by Duplicate), set with `z`/`Z` in the Bottom View or "Context ▸" in the tab menu, shown as "±N" on the tab's name. N = 0 is today's tab exactly.

**N counts messages**: a Parent Line with its Continuation Lines, as lnav does. ±3 lines around an exception would be three stack frames.

**Context comes from the Main View, inside the Scope, ignoring the Filter.** The lines around a hit are its neighbours as the Main View draws them (Row Order, every Source File). A line the Scope hides is never context; the Filter, including its Time Range, does not limit context, since showing what the Filter removed is the point. The Scope plays the part of Kibana's pinned filters.

**Context rows are muted and never count.** The Find bar's numbers, Focus Find's ↑↓ and "Bookmark all lines" see hits only; Find Filter narrows the hits first, then context is built around those kept. Blocks that overlap or touch merge; between two blocks a Context Rule (a line on the top edge of a row, not a row, like the Time Gap) says how many lines were skipped. Copy and Export write `--` between blocks, as grep does.

**Bookmark-kept lines** (ADR-0040 draft) get no context of their own.

It is built off the UI thread from the hit `RowSet` and the Continuation flags, without reading text; changing N reuses the hits.

## Considered Options

- **Context as a temporary mode that drops the Filter** (Kibana, Datadog "View in context"): rejected, log_nsh already has the full view open above; the gap is context for many hits at once.
- **Count raw lines like `grep -C`**: rejected, see above.
- **Context limited to the hit's own Source File**: not the default, because the Main View's interleaving is what the user reads and the current line must sync to the same neighbours; kept as an open question for busy multi-Device Live Log Spaces.
- **Context within the Filter**: rejected, it would only list more hits.
- **A separator row with `--`**: rejected, a row is a line; a separator row would shift positions and break Line Selection.
- **One N per Log Space, or kept across restarts**: rejected, the Focus is situational (ADR-0040) and Focus Find/Find Filter are already per tab and session only.
- **A stepper in the Find bar**: rejected, the Find bar holds only Find things.

## Consequences

- A Focus Tab can now list rows that are not hits; "the lines a Focus Tab lists" in CONTEXT.md is split into hits and context rows, and every count says hits.
- Export with N > 0 adds `--` lines; each other line is still as stored.
- A Main View selection on a context row now selects it in the tab (before, nothing was selected there).
- Asymmetric context (`-A`/`-B`) and a larger cap are left for later.
