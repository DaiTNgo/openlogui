## Context

Today (CONTEXT.md, ADR-0008, ADR-0021):
- The **Main View** shows every line of the files; the **Filter** narrows only the **Bottom View** (every Focus Tab lists the lines passing Filter and Search).
- The **Filter** (`log_core::filter::FilterState`: Value State per value, ADR-0024; Custom Value "contains"; Time Range kept apart in `TabView.time_from/to`) is not kept across restarts (Filter definition, ADR-0030), though the `log-filter` spec still says it is restored ("Filter và Marker theo view").
- **Sources** ticks: unticked, a source's lines leave "the Main View and the Bottom View" but it is still read. As built (`log_nsh/src/live/sources.rs`) a tick is a Filter Hide on SOURCE; the grid draws every row (`grid.rs` uses the Filter only for the ruler and counts). Task 1.1 confirms.
- `log_core::filter` already accepts a Custom Value on `message` (tests in `filter.rs`); the native shell's Filter section offers no Message card.
- Lines are read through the Line Index (`line-offset-index`); remote lines go to the Remote Cache (`remote-local-cache`); Live sources keep a Live Window; row sets are Roaring (`row_set::RowSet`); columns and distinct values are detected at load (`filter_index`).
- `quick-hide-and-saved-filters` (0/20 tasks) proposes Hide/Show from a cell writing the Filter, and Saved Filters.

The user's decisions (2026-12-19):
1. The Main View is the overview of **what I care about**; the Focus is for **one situation**.
2. **raw → Scope**: a line that meets the Scope is kept and processed; a line that does not is **not kept anywhere**.
3. Widening the Scope reads re-readable sources again; one-way streams only get new lines.
4. Changing the Scope never removes held lines by itself; it applies to lines read from then on. **Drop them now** removes the held lines outside the Scope on request (user, 2026-12-19).
5. Gutter keeps a file's own line numbers; one-way streams are numbered over kept lines.
6. A bookmarked line outside the Scope is not shown (it is not kept).
7. Each Log Space keeps its Filter across restarts (reverses ADR-0030); Search is not kept (Search History is app-wide).
8. MESSAGE takes Custom Values in both Scope and Filter.
9. The default Saved Scope (★) applies to new Log Spaces of its format.
10. The Filter's value lists come only from kept lines.
11. Saved Filter for the Focus is another change.

## Goals / Non-Goals

**Goals:**
- One sentence model: **the Scope decides which lines are kept; the Filter and Search decide which kept lines the Focus lists.**
- Noise never costs memory, disk or attention: it is dropped at ingest.
- Always see that a Scope is on and how much it dropped; never lose a line that cannot be read again without being told first.
- Reuse the parser, `filter_index` value detection and the Filter's matching rules; no second matching engine.

**Non-Goals:**
- A Scope on time (the Time Range stays in the Filter).
- Regex in Scope or Filter (ADR-0005).
- Keeping dropped lines anywhere "just in case" (that would undo decision 2).
- Saved Filters (another change), Copy view settings (another change, D13), Follow ID.

## Decisions

### D1. Two names, two sections, one rule each
- **Scope** — which lines are **kept** (and so what the Main View shows). Rarely changed. Kept across restarts.
- **Filter** — which kept lines the **Focus** lists. Changed often. Kept per Log Space across restarts with its Time Range (reverses ADR-0030); its pause is not kept. **Search** is not kept: Search History, app-wide, brings it back.
- Sidebar sections: **Scope, Filter, Highlights, Columns**. Headers: "Scope — which lines are kept", "Filter — what the Focus lists". Verbs: **Hide** (Scope) and **Focus on** (Filter).
- Internally both use `ColumnFilter` and the same pass rule (ADR-0024, rule 18, Unicode folding), held apart (`TabView.scope`, `TabView.filter`). The user never sees one as a mode of the other.
- *Alternatives:* a "pin to Main View" switch on Filter conditions (rejected: one condition with two meanings); a Scope that only hides from the Main View and keeps the lines (rejected by the user: noise must not be kept).

### D2. Where the Scope is tested: at ingest, per Parent Line
- A Scope is compiled to a `ScopeTest` (value conditions as folded strings per column key, MESSAGE texts as folded needles) and run where a line is parsed into its columns, before it is written anywhere:
  - static files and archives: in the load pass that builds the Line Index and detects columns — kept lines' offsets only go into the index;
  - Local Live File / Remote File / Remote Command / Logcat / Browser Console / Terminal Log Space: in the batch worker, before the Live Window and the Remote Cache writer.
- A Continuation Line is decided with its Parent Line (rule 19): the parser already groups them; the group is kept or dropped whole. A line with no Parent Line (above the first line with a time, or in a log with none) is its own group and is tested alone.
- Value conditions read the parsed column; MESSAGE texts read the Parent Line's message with the Search scanner's Unicode fold.
- The column set a Scope can name is the Filterable Columns (≤1000 values) plus MESSAGE and SOURCE.

### D3. Re-readable sources vs one-way streams
- **Re-readable**: local file, Local Live File (its file stays on disk), a file unpacked from an archive, Remote File (as far as the remote still has it; rotated-away history is gone).
- **One-way**: Logcat, Remote Command, Terminal Log Space, Browser Console (and any future stream such as Docker containers or a receiver).
- **Widening** (a Hide removed, a Show added, conditions cleared, Scope off, Undo of a narrowing): re-readable sources are read again in the background with the new Scope (progressive, like a first open; the current line is kept); one-way streams only keep new lines from then on.
- **Narrowing** (user, 2026-12-19, reversing the earlier "drop at once"): a Scope change only affects lines read from then on, for every kind of source. Lines already held stay, outside the Scope or not, until they leave the Live Window. The toast says "Not kept from now: tag “chatty” · 1 204 held lines stay". **Drop them now** (in the chip and the Scope section) drops the held lines outside the Scope at once from memory, the Line Index, the Live Window and the Remote Cache, with Undo at the level of conditions only (dropped lines do not come back). Held lines outside the Scope are drawn muted. A static file is read again when its Scope changes (nothing is lost by it).
- **Hints instead of a confirmation**: the Scope section and the Filter section each carry their own always-visible muted hint under the header. Scope: "Lines outside the Scope are not kept. Files are read again when you widen it; Logcat, commands, terminals and browser consoles only get new lines." (only the kinds of source the Log Space has). Filter: "Narrows only the Focus below. The Main View keeps every kept line." The hint never blocks anything.
- *Alternative:* drop held lines at once on every narrowing (the first decision, reversed: the user prefers to lose nothing by default and drop on request).
- *Alternative:* a Drop / Cancel bar before dropping one-way lines (rejected by the user: a hint is enough).
- *Alternative:* keep a hidden copy of dropped lines for Undo (rejected: decision 2).

### D4. The Scope chip and Show all lines
- Whenever the Scope has conditions, the Main View's view bar shows **"Scope · 3 hidden · 18 204 lines dropped"** (D = lines dropped since the view was loaded), and, when held lines lie outside it, **"· 1 204 held outside"** with a **Drop them now** button. Pressing the chip opens the Scope section.
- **Show all lines** turns the Scope **off** (conditions kept): every new line is kept, re-readable sources are read again; dropped stream lines do not come back. The chip reads "Scope off". Turning it on again is a narrowing (D3). Any condition change turns it on. "Off" is not kept across restarts.
- *Alternative:* draw dropped lines muted while off (impossible: they are not kept).

### D5. Hide from a cell, Focus on from a cell
The Line Menu on a cell of a Filterable Column (not a Continuation Line's `_`) offers **`Hide tag “chatty”`** (Scope, Hide → D3 narrowing) and **`Focus on tag “chatty”`** (Filter, Show; opens the Bottom View). On text selected in a MESSAGE cell, the Selection Menu offers `Hide lines containing “…”` and `Focus on lines containing “…”`. Toast: "Not kept from now: tag “chatty”". The sidebar is not opened.

### D6. Sources ticks are the Scope's SOURCE condition
Unticking a source writes Hide on its SOURCE value in the Scope (kept so for consistency, user 2026-12-19), so its lines stop being kept (D3: a Remote File is read again when ticked back; a Remote Command or Logcat only resumes from new lines). *Confirmed (task 1.1, 2026-12-19):* today `live/sources.rs` `set_shown` is `FilterState::set_value("source", name, Hide|Off)` on the view's Filter; the source is still read (its module comment says so), and `grid.rs` uses the Filter only for the ruler lanes and counts, never to drop a row from the Main View. This changes the old "still read" behaviour: the connection may stay open, but nothing of it is kept. The Sources list and the Scope's Sources card show one state; "2 of 3" stays. A session's Filter SOURCE Hide moves into the Scope on load.

### D7. Kept across restarts; Saved Scopes; default
- A Log Space (and a File View) keeps its Scope and its Filter (with Time Range) in its state. On reopen the Scope is applied **before** the first line is read. A Source File Shown Alone uses the Log Space's Scope.
- **Saved Scope**: a named copy of the Scope's column and MESSAGE conditions (not SOURCE), per Log Format (`FormatKey` as Highlight Templates) in `saved_scopes.json`; save, apply (replace + D3), overwrite, rename, delete (Undo); columns missing from the view are dropped on apply with a count.
- **Default (★)**: at most one per format; a new Log Space of that format starts with it, from the first line; the chip shows from the first frame. Existing Log Spaces are not changed.
- Agents may change the Scope through Commands (they may do what the user can, ADR-0025), with the same effect as the user's change; they never touch Saved Scopes.

### D8. Line numbers and navigation
- File-backed rows keep the file's own line numbers (gaps where lines were dropped; matches `grep -n` and stack traces); a notch between two rows of one file with a gap ("41 lines not kept (outside the Scope)").
- One-way streams have no file line number: rows are numbered 1, 2, 3… over kept lines (per Generation as today).
- Go to line N not kept → next kept row + "Line N is outside the Scope". Go to time → first kept row at or after. Next/Previous Error, Warning, Break, Bookmark, Marker over kept rows. A Scope change keeps the current line if kept, else the nearest kept row after it.

### D9. Everything sees only kept lines
Search, Matches and their count; the Overview Ruler and Ruler Lens (their lanes still follow the Filter, over kept rows); status bar error/warn counts; time histogram, Time Gap, Time Delta; Filter value lists; Bookmarks and Markers (a dropped line shows "no longer held", as a line out of the Live Window does); Compare; Copy as one file (writes kept lines, opens with the same Scope); MCP tools (no `scope: "all"` — there is nothing else). `get_state` reports the Scope and the dropped count.

### D10. Filter value lists and the Scope's own lists
- The Filter lists values from kept lines only (decision 10).
- The Scope lists values from kept lines **plus** every value that has a condition in the Scope (a hidden value has no kept line, yet must stay visible to be unhidden). A value never seen yet can be typed as a Custom Value.

### D12. Performance
- Ingest cost: one Scope test per Parent Line on columns the parser already produces; MESSAGE needles add a folded `contains` per line (same as one Search Phrase). Static loads already parse every line for column detection (`filter_index`), so the Scope rides that pass; task 1.3 measures 10M lines with and without MESSAGE texts.
- Probe (task 1.3): `scope_probe` in `log_core/src/index/scoped_tests.rs` indexes a generated 10M-line file with no Scope, with a Scope hiding about half (one module value) and with a MESSAGE text no line says; run `cargo test -p log_core --release -- --ignored scope_probe --nocapture`. Numbers pending.
- Savings: dropped lines cost no index entry, no Live Window slot, no Remote Cache bytes — the Live Window holds more useful lines.
- Drop them now: one pass over the held lines (`LiveFile::drop_outside`), then the Line Index and cache are written again from what is kept.
- Widening: a re-read in the background, progressive, the old rows drawn until the new ones are ready.
- The Focus is `filter ∧ search` over kept rows.

### D13. Direction: Copy view settings (another change)
Copy the Scope, Filter, Search (with Regex Switch) and Highlight Rules as one short text; pasting applies it with Undo (the Scope part following D3), reporting columns not present. No log lines in it.

## Risks / Trade-offs

- [A line that mattered is dropped and cannot be read again] → the Scope's hint says so up front; the toast and the chip count dropped lines; for new Log Spaces from a default Saved Scope the chip shows from the first frame. No confirmation, by the user's choice.
- [An agent narrows the Scope of a stream] → same as the user; the toast and chip show it, and the agent group (ADR-0025) records the change.
- [A user forgets the Scope and thinks the log is short] → the chip is always on the Main View while the Scope has conditions; Go to line says "outside the Scope"; Gutter gaps and notches.
- [Unticking a source now stops keeping it] → stated in the Sources list's tooltip ("Unticked: its lines are not kept"); Remote Files come back by re-reading.
- [Re-reading a large file on every widening] → background and progressive; value-only toggles reuse the detected columns; a quick on/off is coalesced.
- [Counts change meaning] → documented as BREAKING; the chip shows why.

## Migration Plan

- Session state: Scope empty by default (every line kept, as today); a Filter SOURCE Hide moves into the Scope; the Filter is saved from now on (old sessions had none saved).
- `quick-hide-and-saved-filters`: trimmed to its Search History completion (task 7.1).
- Rollback: an empty Scope behaves exactly as today.

## Open Questions

Found while implementing (2026-12-19). Items 1–3 are settled (user chose "skipped runs + line table"); item 4 is still open:

*Settled — how it is built (`log_core::index`):* a dropped line's bytes count to the length of the kept line before it (`LineIndex::skip`), so every reader that slices lines by length still works and `line_text` ends a line at its first line break; a sparse `SkipTable` (`FileIndex::skips`) gives a row its file number (`file_line(row)`, `IndexedFile::line_number`, `LogEntry.index/parent`). A worker reads the lines at the top of a block that have no time apart (`Head`); `add_block` keeps or drops them by the group of the latest Parent Line (`IndexedData::group_dropped`, kept in the Index Cache, which is now version 2 and keyed by the Scope). A cut-off last line is read again with its group on `extend`. `scope::LineKeeper` does the same for batches of a Live source, `Scope::kept_rows` for narrowing held rows.

1. **The Line Index has no gaps.** `index::LineIndex` stores only line lengths (varints) and per-128-line block bases, so line `n` starts at `base + Σ lengths`; `MetaTable`, `FilterIndex` (value ids per row), `Arrival` tables and `LogEntry.parent` all treat *row = file line − 1*. Dropping a line at ingest needs (a) a way to skip its bytes (a per-block base already exists, so a gap could end a block early, or a length can be stored as a "skip" varint) and (b) a row → file line number table for the Gutter (D8). Decide: extend `LineIndex` with skipped runs plus a sparse `line_no` table, or keep a separate `kept_lines: RowSet`-like list of file line numbers.
2. **Parallel indexing and Parent Line groups.** Workers read blocks in parallel (`index_block`) and push columns before the ordered `add_block`; a block's leading Continuation Lines (`Role::Unsettled`) belong to the previous block's last Parent Line, whose Scope decision is only known when the blocks are added in order. Columns (`ChunkColumns`) are already pushed for those lines. Decide: workers keep a per-line keep flag for Parent Lines and hold the unsettled head back (settled in `add_block`, like `settled_max_chars`), or run the Scope test in the ordered stage.
3. **Index cache.** `index::cache` saves the Indexed data of a file; a cache built under one Scope is wrong under another. It needs the compiled Scope (or its hash) in its key, or the cache must be skipped while a Scope applies.
4. **Lines with no Parent Line** — settled (user, 2026-12-19): each is its own group and is tested alone, so a log with no timestamps is narrowed line by line. Indexing reads such lines at the top of a block both ways (`Head::own`) and picks when the block is added (`IndexedData::parent_seen`).

None left from the user's review of 2026-12-19: unticking a source stops keeping its lines from then on (consistent with the Scope); changing the Scope never removes held lines by itself, and **Drop them now** does it on request (user, 2026-12-19).
