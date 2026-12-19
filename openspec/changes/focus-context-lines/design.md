## Context

Today (CONTEXT.md, ADR-0008, ADR-0021, `openspec/specs/focus-tab`):
- Every **Focus Tab** lists the lines passing Filter ∩ Search, then its **Find Filter** narrows further. The Main View always shows every line (every line in the **Scope** once `main-view-scope` lands, ADR-0040 draft on `claude/fervent-wu-977226`).
- The list is built in `focus_pane::list_lines`: off the UI thread it intersects the Search `RowSet` with the Filter `RowSet`, then `with_traces` appends, after each listed line, the **Continuation Lines** that follow it (up to `MAX_TRACE` = 500), so a hit always shows with its stack trace. `Listed { rows, cont }` is what the tab paints.
- The Find bar holds only Find things (focus-tab "Thanh Find chỉ chứa thứ của Find") and always says one number ("1 204 lines", "3 of 41", "41 of 1 204 lines").
- The Bottom View's current line and the Main View's selection always follow each other.
- Single keys without ⌘ are allowed when the keyboard is not in a field (Keymap; `u`/`U` already go to Bookmarks). `z`/`Z` are free.
- `main-view-scope` D7 adds **Bookmark-kept lines**: a bookmarked line is listed in every Focus Tab even when Filter or Search leave it out, muted, "Kept by Bookmark 2", counted as "+M bookmarked", still narrowed by Find Filter. This change does not redo that; it fits with it.

Research §2.3 names two schools: context as a temporary mode that drops the filter (Kibana, Datadog), or context always available in the full view (klogg, log_nsh). log_nsh already has the second; this change adds the `grep -C` / lnav form **inside** the narrowed list, so the user can read many hits with their lead-up without leaving the Focus.

## Goals / Non-Goals

**Goals:**
- Read the N messages around every hit in a Focus Tab, with clear block boundaries, in one keystroke.
- N = 0 is exactly today's Focus Tab (no rule, no muted rows, same counts).
- Never show a line the Main View does not show; never change what counts as a hit.
- No new scan of the text: built from the row sets and the Continuation flags already held.

**Non-Goals:**
- Asymmetric context (`-A`/`-B` separately). One N both sides; revisit if asked (Open Question 3).
- Context counted in time ("±2 s around each hit") — the Time Range and Go to Time cover time.
- Context in the Main View (it already is the context) or in Compare.
- Remembering N across restarts or reopen.
- Changing Bookmark-kept lines (owned by `main-view-scope`).

## Decisions

### D1. Per Focus Tab, session-only, default 0
- Each Focus Tab has its own **context size** N, like its Focus Find and Find Filter: tab 1 can list bare hits while tab 2 shows ±5 around the same hits. All Focus Tabs still list the same **hits** before their Find Filter (unchanged rule).
- A new tab starts at 0; **Duplicate tab** copies N; nothing of it is kept over a reopen or restart (as the Find Filter, CONTEXT "Find Filter").
- *Alternatives:* one N per Log Space (rejected: two tabs on the same hits with and without context is a real use, and the Focus Find is already per tab); remembered per Log Space (rejected: the Focus is situational, ADR-0040's split; a tab reopened with hidden context rows would surprise).

### D2. How N is set
- **`z` more, `Z` (⇧z) less**, while the keyboard is in the Bottom View (a row of a Focus Tab was the last thing pressed, as ⌘F's Focus Find rule) and not in a field. Steps: **0, 1, 2, 3, 5, 10, 20**; `z` at 20 and `Z` at 0 do nothing and the status line says the limit. Keymap commands `focus_pane.more_context` ("Focus: More Context") and `focus_pane.less_context` ("Focus: Less Context"), rebindable, in the Command Palette.
- The tab's right-click menu gains **Context ▸ None · ±1 · ±2 · ±3 · ±5 · ±10 · ±20** (current one ticked).
- The tab's name shows **"±3"** after its number while N > 0 (beside the funnel when both), so a tab with context is always visibly so. The Find bar does **not** get a control: it holds only Find things.
- A status line on change: "Context ±3 messages".
- *Alternatives:* a stepper in the Find bar (rejected: breaks "Find bar holds only Find"); arbitrary N typed (rejected: the steps cover grep habits, Kibana's 5 and a stack-trace-heavy 20; typed numbers add a field for no gain). Cap 20: beyond that the Main View is the better reader (Open Question 2).

### D3. N counts messages, not lines
- A **message** is a Parent Line with all its Continuation Lines (as lnav: "counted in whole messages, including any continuation lines"). A line before the first timestamp (no Parent Line) is one message on its own. A Chunked Record shown as one row is one message; Chunks shown as rows of their own are one message each (they each have their timestamp).
- Context before a hit is the N whole messages above the hit's message; after, the N whole messages after it. A hit that is itself a Continuation Line (Search matched inside a stack) takes its Parent Line and siblings as part of its own message, never as context. `with_traces` already lists the trace after a hit; with N > 0 the lines above it within its message (its Parent Line and earlier Continuation Lines) are listed too, as part of the hit's message. With N = 0 nothing changes.
- *Alternative:* raw lines like `grep -C` (rejected: ±3 lines around an exception is three stack frames, which says nothing; the user's unit is a log record).

### D4. Which rows context may take: the Main View's, not the Filter's
- Context is the hit's neighbours **in the Main View**: the rows in the Scope, in Row Order, across every Source File of the Log Space, as the Main View draws them. So the block reads exactly as the Main View does around that line, and the current-line sync (D6) lands on the same neighbours.
- **Never outside the Scope**: a line the Scope hides is skipped as if absent, so context never brings back noise the user removed from the overview. With the Scope paused (Show all lines), every row is a candidate, as in the Main View.
- **The Filter does not limit context** (including its Time Range): showing what the Filter removed is the point (Datadog "even if they don't match your filter"). The Scope is the pinned layer, the way Kibana keeps only pinned filters in surrounding documents.
- *Alternatives:* neighbours within the same Source File only, like grep per file (rejected as default: the Main View's interleaving is what the user reads; but useful in a busy multi-Device Live Log Space — Open Question 1); context inside Filter (rejected: then it only re-lists hits).

### D5. How context rows and blocks look
- **Context rows**: text muted (the same muted tone as Bookmark-kept rows, so "muted = not a hit" is one rule), cell backgrounds and Highlight Rule tints at reduced strength; Markers, Level Markers and the Bookmark Gutter bar show as usual; Search Matches on a context row are painted only when Search Highlight is on, as on any row, but muted. Hovering a context row's Gutter says "Context of line 1 482".
- **Hits** look as today.
- **Context Rule** (the `--`): where a block's first row is not the next row in the Main View after the previous block's last row, a thin rule is drawn along the top edge of that first row, with a label starting in the Gutter: "214 lines" (rows of the Main View skipped between them, in the Scope). Like the Time Gap it **is not a row**: no line number, no height change, never a Match, never selectable; Copy writes it as `--` (D8). No rule above the first block. With N = 0 no rule is drawn (today's tab).
- **Merging**: blocks that overlap or touch (the next block starts at or right after the end of the previous) are one block; a row is never listed twice. A row that is a hit and inside another hit's context is a hit.
- *Alternatives:* a separator row with `--` text (rejected: shifts row positions, breaks "a row is a line", and Line Selection would have to skip it); colour-banding alternate blocks (rejected: conflicts with Highlight Rules).

### D6. Current line, Find and Main View sync
- A context row is a row of the tab: clicking it makes it the current line, the Main View follows, the Inspector shows it. A Main View selection on a line that is a context row of the open tab selects that row in the tab (today a line the tab does not list selects nothing there).
- **Find (Focus Find)** finds and steps among **hits only**: the Find bar's numbers ("3 of 41", "41 of 1 204 lines") never count context rows. With **Find Filter** on, it narrows the hits first, then context is built around the hits it kept (grep: filter, then `-C`). So `±3` + Find `payment` + Find Filter = the payment hits with their lead-up.
- **Find bar number**: unchanged, hits only ("1 204 lines"); context rows add nothing to it. The tab name's "±3" is what says context is on.
- **Changing N** keeps the current line where it is on screen when it is still listed, else selects its hit (a context row removed by `Z` gives way to the hit it belonged to).
- Search next/previous in the Main View, next/previous error etc. are unchanged (rule 41, a jump never narrows).

### D7. Live Log Space
- When a batch arrives, the tab extends only its tail: a new row within N messages after the last hit joins that block as trailing context; a new hit pulls the up-to-N messages before it (already held) and opens or extends a block; the rule label updates. Rows above are untouched, so the scroll position holds (focus-tab "Focus Tab bám dòng mới ở Live").
- A message still growing (its Continuation Lines arriving in the next batch) counts as one message as its lines come.
- A row that leaves the Live Window leaves the tab; a block cut at the top starts under the Break.
- The Find bar's number grows by hits only.

### D8. Copy, Export, Bookmark all
- **Copy** (group button) and **Export lines…** take what the tab shows: hits and context rows as stored, and between two blocks one line `--` (as `grep -C`). With N = 0 nothing changes (no `--`). Export keeps "as stored" for each line; `--` lines only appear with context on, and are the file's only addition.
- **Copy of a Line Selection** in the tab copies the selected rows only, context rows included if selected, never `--`.
- **Bookmark all lines** takes the hits (with their Continuation Lines), not context: a Bookmark is evidence the user chose; ±3 of noise would flood it. Selecting rows and pressing `B` still bookmarks any row, context or not.
- *Alternative:* Copy hits only (rejected: the user sees blocks; pasting blocks without their lead-up loses what they read).

### D9. Bookmark-kept lines (`main-view-scope` D7)
- A Bookmark-kept line is not a hit: it gets **no context of its own** (a list of evidence lines each with ±N would flood the tab and is what the Bookmarks Tab is for).
- One that falls inside a hit's block shows once, with its Bookmark-kept look and tooltip; it is not a context row too. Its "+M bookmarked" count is unchanged.
- A Bookmark-kept line outside every block is a block of one: with N > 0 a Context Rule is drawn above it and above the next block, as between any two blocks.
- Before `main-view-scope` lands there are no Bookmark-kept lines; nothing here needs it.

### D10. Performance
- **Order of work** (all off the UI thread, in the existing `blocking` step of `list_lines`): `hits = Scope ∩ Filter ∩ Search` (`RowSet` AND, as today) → Find Filter (as today) → **expand** → `with_traces` (now also before, within a message) → publish. Bookmark-kept rows are OR'ed after expansion.
- **Expand**: walk the hits ascending with one cursor over the Scope's rows (`RowSet::partition_point`/`get`, rank/select; a plain `0..n` range before the Scope exists). For each hit, step back over N message starts (`rows.continues(k)` tells a Continuation Line, each message capped at `MAX_TRACE` lines as today) and forward likewise; when the next hit falls inside the current block's reach, extend instead of starting a block. One pass, `O(listed rows)`; no text read, no new index.
- The result keeps `rows` (sorted, unique), a `RowSet` of context rows (`roaring`, cheap to test while painting) and the block starts (for rules and `--`).
- **Changing N** reuses the cached hits of the tab (kept with `Listed`) and redoes only the expansion; `seq` guarding drops a stale result as now.
- **Worst case**: dense hits approach every Scope row (≤ the Main View's rows); at 10 M rows that is the size `rows: Vec<usize>` already reaches when Search matches everything. Task 1.3 measures expansion on 10 M rows with 1 M hits at ±20.
- Live (D7) expands only the tail block on each batch.

## Risks / Trade-offs

- [A muted context row read as a hit] → muted text, the "±N" on the tab name, Find numbers that ignore context, and a Gutter tooltip.
- [Context across interleaved files is noise in a multi-Device Live Log Space] → the Scope removes noise sources; per-file context is Open Question 1.
- [Two muted meanings (context / Bookmark-kept)] → same meaning to the reader ("here, not a hit"); the tooltip says which.
- [Copy/Export with `--` is not "as stored"] → only with N > 0; each line is still stored text; `--` is grep's well-known separator.
- [Big N on dense hits lists the whole log] → cap 20; at that point the list approaches the Main View, which is harmless.
- [Current-line sync now selects context rows] → it was "selects nothing" before; it is strictly more useful.

## Migration Plan

- Nothing to migrate: N starts at 0 everywhere and is not stored. With N = 0 the tab is byte-for-byte today's (tests in task 2.x pin that).
- If `main-view-scope` lands first, D4 reads its Scope `RowSet`; if this lands first, the Scope is every row and D9 is dormant.
- Rollback: drop the keys and menu; N stays 0.

## Open Questions

1. **Context within the hit's Source File only** — as an option ("Context: same file") for multi-file Log Spaces, or never? Proposed: Main View order only, revisit after use.
2. **Cap at ±20** — enough, or allow ±50 for stack-trace-free logs?
3. **Asymmetric context** (`-B`/`-A`, e.g. "5 before, 0 after" for "what led to this error") — add later as `⌥z`/`⌥Z`?
4. **Bookmark all lines** with context on: hits only (proposed) or what the tab shows?
5. **Remember N per Log Space** while the app runs (like Filter), rather than per tab session only?
