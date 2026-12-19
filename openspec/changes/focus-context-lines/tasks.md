## 1. Core: blocks from hits (log_core / focus_pane, no UI)

- [ ] 1.1 Add `context: u8` (one of 0,1,2,3,5,10,20) to `FTab`; `new_tab` starts at 0, `duplicate_tab` copies it; not written to `FocusPaneState`
- [ ] 1.2 Write a pure `expand_context(rows: &impl Rows, scope: Option<&RowSet>, hits: &[usize], n: usize) -> Blocks` (sorted unique rows, a `RowSet` of context rows, block start positions), counting messages with `rows.continues`, each message capped at `MAX_TRACE`; overlapping/touching blocks merge; a hit inside another's context stays a hit; unit tests for: N=0 identity, stack trace as one message, hit inside a stack, merge, Scope rows skipped, first rows before any timestamp
- [ ] 1.3 Measure `expand_context` on 10 M rows with 1 M hits at ±20 (bench or ignored test); note numbers in the change
- [ ] 1.4 Add a rank/select helper on `RowSet` if 1.2 needs one (no new dependency)

## 2. Listing

- [ ] 2.1 In `list_lines`, keep the hits (after Find Filter) with `Listed`; run `expand_context` before `with_traces` in the same `blocking` step; Bookmark-kept rows (when `main-view-scope` is in) are OR'ed after, not expanded
- [ ] 2.2 Changing N re-runs only the expansion from cached hits, guarded by `seq`; old list stays until the new one is published
- [ ] 2.3 Test: with N = 0 `Listed.rows`/`cont` are identical to today for a fixture with Search, Filter and Find Filter
- [ ] 2.4 Live: on a batch, extend only the tail block (trailing context, new hit pulling messages before it); rows above do not move; test with a growing fixture

## 3. Painting and interaction

- [ ] 3.1 Paint context rows muted (Bookmark-kept tone), Highlight Rule tints reduced, Markers / Level Markers / Bookmark bar unchanged; Gutter hover "Context of line N"
- [ ] 3.2 Draw the Context Rule on the top edge of each block's first row but the first, label "N lines" from the Gutter, not a row (like Time Gap); none when N = 0
- [ ] 3.3 Tab name shows "±N" after its number when N > 0
- [ ] 3.4 `count_text` and `find_step` use hits only; Find never stops on context rows
- [ ] 3.5 Current line: clicking a context row syncs the Main View and Inspector; a Main View selection on a context row selects it in the tab; changing N keeps the current row in place or falls back to its hit

## 4. Commands, keys, menu

- [ ] 4.1 Keymap commands `focus_pane.more_context` / `focus_pane.less_context` with defaults `z` / `shift-z`, active only when the keyboard is in the Bottom View and not in a field; Command Palette names "Focus: More Context" / "Focus: Less Context"; keymap tests
- [ ] 4.2 Tab right-click menu "Context ▸ None, ±1, ±2, ±3, ±5, ±10, ±20" with the current one ticked
- [ ] 4.3 Status line "Context ±N messages" / "No context" and the limit message at 0 and 20

## 5. Copy, Export, Bookmark all, MCP

- [ ] 5.1 `lines_text` / `export_lines` write hits and context rows as stored, with one `--` line between blocks when N > 0; unchanged when N = 0; tests
- [ ] 5.2 Line Selection copy in the tab: selected rows only, never `--`
- [ ] 5.3 `bookmark_all` takes hits (with Continuation Lines) only; test
- [ ] 5.4 MCP: the Focus Tab state an agent reads reports its context size; rows it reads mark context rows

## 6. Docs

- [ ] 6.1 CONTEXT.md: add **Context Lines** and **Context Rule**; update Focus Tab (context size, name "±N", Copy/Export), Focus Find (hits only), Find Filter (narrows before context)
- [ ] 6.2 Accept ADR-0044 (draft in `docs/adr/`) once Open Questions 1–5 are answered
- [ ] 6.3 After `main-view-scope` lands: check D4/D9 against its final Scope and Bookmark-kept specs
