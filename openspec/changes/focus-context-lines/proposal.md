## Why

A Focus Tab lists only the lines that pass Filter and Search (ADR-0008). To read what happened just before and after a hit, the user clicks it and reads the Main View, one hit at a time. Every tool people debug with also offers the other way, the lines around **every** hit right in the narrowed list: `grep -C` with `--` between groups, lnav's `z`/`Z` counted in whole messages, Kibana's ±5 surrounding documents, Grafana's Show context (research `docs/research/log-debugging-user-behavior.md` §2.3, §6.2 gap #4). Reading ten timeouts with three messages of lead-up each is one scroll instead of ten round trips. The user agreed on 2026-12-19.

## What Changes

- **Context Lines per Focus Tab**: each Focus Tab has a context size N (0 by default, which is today's tab exactly). With N > 0 the tab also lists the N messages before and after each hit, a message being a Parent Line with its Continuation Lines (as lnav counts).
- **Set from the keyboard and the tab**: `z` shows more context, `Z` less (steps 0, 1, 2, 3, 5, 10, 20), while the keyboard is in the Bottom View; the tab's right-click menu has "Context ▸ None, ±1, ±2, ±3, ±5, ±10, ±20"; Command Palette commands for both. The tab's name shows "±3" while N > 0. Session-only, like the Find Filter; Duplicate copies it.
- **Context rows look different and do not count**: muted text (Markers, Level Markers and the Bookmark bar still show), and they are never counted in the Find bar's number nor stepped through by Find ↑↓.
- **A `--` rule between blocks**: where two blocks are not next to each other in the Main View, a thin rule on the top edge of the next block's first row says how many lines were skipped ("214 lines"); overlapping or touching blocks merge into one, without a rule. The rule is not a row.
- **Context comes from the Main View's rows**: the lines around a hit as the Main View shows them (Row Order, inside the Scope of change `main-view-scope`); never a line outside the Scope; the Filter does not limit context (that is the point).
- **Current line**: a context row can be the current line and syncs with the Main View like any row; changing N keeps the current line in sight.
- **Live Log Space**: a new line within N messages after the last hit joins as trailing context; a new hit pulls its N messages before it.
- **Copy and Export take what the tab shows**: context rows included, with a `--` line between blocks (as `grep -C`); "Bookmark all lines" takes hits only.
- **Bookmark-kept lines** (change `main-view-scope`) get no context of their own; one that falls inside a block keeps its "Kept by Bookmark" look.

## Capabilities

### New Capabilities
- `focus-context-lines`: the context size of a Focus Tab, how it is set and shown, what counts as a message, how context rows and the `--` rule look, which rows context may take (Scope, not Filter), current line, Live, Bookmark-kept lines.

### Modified Capabilities
- `focus-tab`: "Hành động trên cả Focus Tab" — Copy and Export take context rows and the `--` line between blocks; the tab menu gains "Context ▸"; "Bookmark all lines" takes hits only. "Số dòng của Focus Tab" — the number counts hits only, never context rows.

## Impact

- `crates/log_nsh/src/focus_pane.rs`: `FTab` gains a context size; `list_lines` expands hits to blocks off the UI thread after Find Filter and before `with_traces`; `Listed` gains the context rows and block starts; the row painter mutes context rows and draws the rule; `count_text` and `find_step` read hits only; `lines_text`/`export_lines` write `--` between blocks.
- `crates/log_core/src/row_set.rs`: a range/rank helper to walk the Scope's rows around a hit (no new dependency).
- `crates/log_core/src/keymap.rs`: two commands `focus_pane.more_context` / `focus_pane.less_context`, default `z` / `shift-z` in the Bottom View.
- MCP (ADR-0025): the Focus Tab state an agent reads names its context size.
- Docs: CONTEXT.md gains **Context Lines** and **Context Rule**; draft ADR-0044.
- Depends on, but does not need, `main-view-scope` (branch `claude/fervent-wu-977226`): until it lands the Scope is every row and there are no Bookmark-kept lines.
