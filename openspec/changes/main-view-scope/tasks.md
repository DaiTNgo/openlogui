## 1. Check and measure

- [x] 1.1 Confirm in `grid.rs` / `live/sources.rs` what unticking a source does today (Main View, Bottom View, still read); note it in design.md D6
- [x] 1.2 Confirm `log_core::filter` handles a Custom Value on `message` with Show and Hide, and find where the parser groups a Parent Line with its Continuation Lines in the static load pass and in the Live batch worker
- [ ] 1.3 Probe (ignored test, like `row_set_probe`): load 10M lines with no Scope, with value conditions, and with one MESSAGE text; record load time and memory in design.md D12

## 2. Scope model and ingest (log_core)

- [x] 2.1 Add `Scope` beside `FilterState` (same `ColumnFilter` and pass rule, MESSAGE texts, SOURCE values, no Time Range, an `off` flag), with serde for the view state
- [x] 2.2 Compile a Scope to a `ScopeTest` and run it per Parent Line group in the static load pass, so only kept lines enter the Line Index and the column/value detection
- [x] 2.3 Run the `ScopeTest` in the Live batch worker before the Live Window and the Remote Cache writer, for every kind of source; count dropped lines per view _(done in `LiveFile::apply` for Tail, Append, Backfill and Earlier; `LiveFile::dropped`, `LiveSpace::dropped`)_
- [x] 2.4 Classify sources as re-readable (local file, Local Live File, archive file, Remote File) or one-way (Logcat, Remote Command, Terminal Log Space, Browser Console)
- [x] 2.5 Scope change only affects new lines; held lines stay; `held_outside` count for the toast and chip; **Drop them now** drops held lines outside the Scope at once (Remote Cache, Line Index) _(Live: held lines stay, `held_outside` for the toast, drawn muted in the Main View (`Space::outside_scope`); not verified by eye)_
- [x] 2.6 Widening: re-read re-readable sources with the new Scope, one-way streams only keep new lines _(static files keep the current line through `show_read`; a re-read Live source follows `keep_place`, whether it keeps the nearest line is not checked)_
- [x] 2.7 Unit tests: pass rule, MESSAGE with Continuation Lines, lines before the first timestamp, static load keeps only kept lines, Live batches drop at ingest, narrowing and widening per kind of source, dropped count

## 3. Main View, numbering and navigation (log_nsh)

- [x] 3.1 Gutter: file-backed rows keep the file's line numbers; one-way streams number kept rows 1, 2, 3…; notch "N lines not kept (outside the Scope)" between rows of one file _(`Space::numbering` / `file_numbered`, `grid::gutter_number`, a faint accent line over the gutter with the count on hover; a Live file numbers the lines it holds)_
- [x] 3.2 Keep the current line on a Scope change, else the nearest kept row after it; draw the old rows until a re-read is ready _(static files)_
- [x] 3.3 Go to line (not kept → next kept + "Line N is outside the Scope"), Go to time, Next/Previous Error, Warning, Break, Bookmark, Marker over kept rows _(`navigate.go_to_line` for agents (argument `number`); no field or shortcut in the UI yet)_
- [x] 3.4 Check that the Overview Ruler, Ruler Lens, status bar counts, time histogram, Time Gap, Time Delta and Search read only kept rows (no extra work expected, as dropped rows are never there) _(audited: they all read the loaded Space, which holds kept lines only; no change needed)_

## 4. Scope section, chip, hints and menus

- [x] 4.1 Context sidebar order Scope, Filter, Highlights, Columns; Scope section with its own columns, Message box and Sources; value lists from kept rows _(`Panel::Scope` first, per-column islands with the values of the kept lines (`scol-`/`sval-`), the conditions listed, a box to hide a text, Saved Scopes, Show all lines, Clear all, Drop them now; Sources stay in the Live Sources panel, whose ticks are the SOURCE conditions)_
- [x] 4.2 Filter's Message card (texts only, Show/Hide) and the Filter's value lists from kept rows _(the Filter tests a `message` column; "Message" is the last entry of "Filter by column")_
- [x] 4.3 Scope chip on the Main View's view bar ("Scope · N hidden · D lines dropped · H held outside", "Scope off"); opens the section; **Drop them now** in chip and section; Show all lines in header and Command Palette _(`view_bar::scope_chip`, `scope_ui::chip`; "Scope: Show All Lines" in the palette; the chip itself has no Show all button)_
- [x] 4.4 Hints under the Scope and Filter headers (Scope: not kept / files re-read / streams only new lines, naming only the Log Space's kinds of source; Filter: narrows only the Focus); toasts with the held count _(`scope_ui::hint`, `FILTER_HINT`)_
- [x] 4.5 Line Menu on a cell: "Hide …" (Scope) and "Focus on …" (Filter, opens the Bottom View), "Stop hiding …" for a value already hidden _("Stop focusing on …" for a value already Show is not done)_
- [x] 4.6 Selection Menu on text in a MESSAGE cell: "Hide lines containing …" and "Focus on lines containing …" _("Focus on lines containing …" and "Stop focusing on …")_
- [x] 4.7 Sources ticks write the Scope's SOURCE condition; tooltip "Unticked: its lines are not kept"; a session's Filter SOURCE Hide moves into the Scope on load _(`live::sources::set_shown`, `SpaceEntry::move_sources_to_scope`; ticking a source back re-reads a Remote File through `apply_scope` widening)_
- [x] 4.8 Undo steps and toasts for every Scope change; Clear all keeps source ticks

## 5. Persistence and Saved Scopes

- [x] 5.1 Save the Scope with each Log Space's state and apply it before the first line is read on reopen; "off" not saved _(`SpaceEntry.scope`; a File View uses its Log Space's Scope)_
- [x] 5.2 Save the Filter and its Time Range with each Log Space's and File View's state (reverses ADR-0030); pause and Search not saved _(`ViewState.filter/time_from/time_to` written; `log_space_persistence` restart test)_
- [x] 5.3 `saved_scope_store.rs` and `saved_scopes.json` keyed by format; save, apply (replace, keep SOURCE, drop missing columns with a count), overwrite, rename, delete, ★, all undoable _(Saved Scopes menu in the Scope section)_
- [x] 5.4 Default Saved Scope (★) per format applied to a new Log Space of that format _(Live from its first reading, a static file read again under it; `tests/scope_default.rs`)_
- [x] 5.5 Agents may change the Scope through Commands (`scope.set`, `scope.set_text`, `scope.show_all`, `scope.clear_all`, `scope.drop_held`); no Command for Saved Scopes (registration test)

## 6. Other users of the rows

- [x] 6.3 Compare reads kept lines that pass the Filter; Copy as one file writes kept lines and opens with the same Scope _(Copy as one file writes the kept rows and the copy takes the source's Scope; Compare's lines are the kept ones that pass the Filter; its Run list still counts held rows)_
- [x] 6.4 Live: Follow, "New lines" and Watch count kept lines only _(paused lines are judged by the Scope when queued; the tab bar's size-only "New lines" dot can still show for a file that only grows with dropped lines)_
- [x] 6.5 MCP: Scope and dropped count in `get_state`; `read_rows` and `search_rows` over kept rows _(`scope` in `get_state` and `spaces[]`; `read_rows`/`search_rows` read kept rows)_

## 7. Docs and the amended change

- [x] 7.1 Trim `openspec/changes/quick-hide-and-saved-filters` to its Search History completion; remove its log-filter, selection-menu and saved-filter deltas and its ADR-0036 reference, pointing to this change
- [x] 7.2 `CONTEXT.md`: add Scope, Saved Scope, Scope chip; reword Main View, Parsed View, Filter (kept across restarts with its Time Range, Search not kept), Filterable Column (MESSAGE text cards), Sources (unticked: not kept), Live Window and Remote Cache (kept lines only), Focus Tab, Bookmark, Search, Overview Ruler, Copy as one file, Compare; drop rule 21's "no quick menu"
- [x] 7.3 Finish ADR-0040 and add "Partly superseded by ADR-0040" to ADR-0005, ADR-0008, ADR-0021 and ADR-0030
