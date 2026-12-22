# ui-sdk behaviors against nsh

Status column: **nsh-base** = the component gives it, use it; **gap** = ADR-0047 names what nsh-base lacks, hand-written on purpose; **own** = log_nsh has its own, by decision; **not verified** = not looked up yet (look in `nsh-base/src/`, then fix this row). Rules per behavior are paraphrased from ui-sdk's docs; the ones marked (read) were read on ui-sdk.dev, the others only by name.

## Focus and keys

| ui-sdk behavior | What it does | In nsh | Status |
|---|---|---|---|
| createRovingFocus (read) | A group is one Tab stop; arrows move focus; Home/End; Left/Right swap in RTL; Alt never handled, Ctrl/Cmd left alone, Shift does not block; `remember` keeps the last item as the stop | `nsh-base/src/roving.rs`: `Tabs`, `RadioGroup`, `ToggleGroup`, `Toolbar` provide the group through context; items register themselves; disabled items are skipped; RTL handled; the group keeps document order (`watch_order`) | nsh-base |
| createGridFocus (read) | One stop for a grid, arrows by cell, Home/End by row, Ctrl+Home/End corners, PageUp/PageDown by page | `nsh-base/src/data_table/` (`DataTable`, `selection.rs`, `controller.rs`) | gap for the log grid: cells are number/bool/text, no per-cell spans, selection is rows/columns/cells not Line Selection (ADR-0047) |
| createTypeahead | Typing a name jumps to the next enabled item starting with it | `listbox.rs`: `Typeahead`, `Shown::find_typed` (last second of typing) | nsh-base |
| createFocusRecovery | When the focused item is removed, focus goes to a neighbor (next first, else previous) | Only `Toolbar` (roving.rs: the focused item becoming disabled gives the stop to the next enabled, else the one before). No generic recovery in nsh-base, and none in log_nsh (searched 2026-12-22) | gap, ask nsh or write one helper in `kit/`. Needed when a row is removed or undone: Filter values, Bookmarks, Highlight Rules |
| spatialMove / nearestInDirection | Move by on-screen position | None in nsh-base (only in `plot/`) | not present; needed only if Bottom View columns get arrow-key moves between groups |
| keepFocus | Keep focus through a change that moves the element | None in nsh-base (the word appears only in carousel/calendar for unrelated focus) | not present; matters when ADR-0049's ordering moves a focused Filter value |
| registerShortcut / matchesShortcut / formatShortcut | One key registry; platform text for a shortcut | log_nsh Keymap (commands with Shortcuts, per-OS words); `nsh-base/src/keys.rs` binds keys only while a control is focused and not while a text input edits | own (Keymap) + nsh-base. `keys.rs` helpers are crate-private |

## Lists, search, selection

| ui-sdk behavior | What it does | In nsh | Status |
|---|---|---|---|
| createListbox (read) | Highlight moves through enabled options, wraps by default; PageUp/Down by ten; Cmd+Up/Down ends; `focus: virtual` keeps focus in the input (aria-activedescendant); filter contains/startsWith/score | `listbox.rs` (`Listbox`, `Shown`, `Index`): substring filter, sections under headers, step/page/first/last, `follow` keeps the highlight when items change, cost kept low by an `Index` per change of items. Backs `Select` and `Combobox` | nsh-base |
| createSelection (read) | choose / toggle / extend (range from an anchor) / toggleAll, `selectable`, anchor | DataTable selection; the sidebar `Tree` has one `selected` and no ticks | gap for the sidebar tree and Remote browse picker (ADR-0047). Line Selection (gutter select) is own |
| createLasso, createCellRange, cellsToText, textToCells | Rectangle select, range copy and paste as text | Highlight Rules copy/paste as text lines is own; no lasso | own / not needed so far |
| fuzzyScore, matchRanges, matchSegments | Score and mark matches | Search Expression and Syntax/Value Colors are own (ADR-0004, 0019) | own |
| createInputHistory | ArrowUp/Down recalls earlier entries in a field | Two different rules, both own: the Terminal recalls with ↑ older, ↓ newer, past the newest an empty field (`terminal/cmds.rs`); Search and Focus Find open a history list from the clock icon (or a Keymap command), ↑↓ pick inside the list, and while it is closed the field's keys keep their meaning (`search/history.rs`) | own, by decision. Not a bug; do not unify without a ticket |
| createInlineEdit | Edit in place; Enter commits, Esc cancels and restores | Highlight Rule condition (double click, Enter keeps, Esc leaves as it was) | own. Highlight Rule rule is in CONTEXT.md; whether the Bookmark note and tab rename follow it is not verified |
| createVirtualizer | Which rows to render and where | The log grid has its own progressive index and virtualization (ADR-0001, 0003, big-file direction) | own, by decision |
| createStickToBottom | Follow new content unless the reader scrolls up | Follow on Live Log Spaces; Pause | own |

## Popups and layers

| ui-sdk behavior | What it does | In nsh | Status |
|---|---|---|---|
| createPopup (read) | Open, place, focus, close from a preset: popover, dialog (modal), tooltip, hover card. Reasons: trigger-press/hover/focus, escape-key, outside-press, focus-out, window-blur, close-press, imperative. Escape closes the top layer and returns focus to the trigger; modal keeps focus inside; tooltip/hover-card open on focus without moving it | `popup.rs`, `popover.rs`, `tooltip.rs`, `hover_card.rs`, `alert_dialog.rs`, `menu.rs`, `sheet.rs` | nsh-base. The kit's `overlay.rs` and `popovers` should wrap these, not redo them |
| bindLayer / dismissal | Escape and outside press by layer, topmost first | in `popup.rs` | nsh-base (verify when stacking a popup over a dialog) |
| position | Place beside an anchor with collision padding | in `popup.rs` | nsh-base |

## Drag, move, resize

| ui-sdk behavior | What it does | In nsh | Status |
|---|---|---|---|
| createReorder / createTreeReorder / createTransfer | Reorder (and move between lists) by pointer **and keyboard**, with a screen reader message | Highlight Rules (drag a row), Bookmarks cards (reorder, "Move to ▸"), Filter values (ADR-0049), Bottom View columns (ADR-0034) | own. Found 2026-12-22: Bookmarks cards (⋮⋮ "Drag to reorder") and Highlight Rules ("Drag to reorder: the rule on top wins") reorder by pointer only; the `index` argument of the Bookmark Command is the only non-pointer way. No keyboard reorder and no announcement: a gap against ui-sdk's rule (WAI-ARIA has no fixed keys; pick one and record it). Decided UX stays: ADR-0034 (long press lifts), drag by tab |
| bindDrag, dragThreshold, bindDragPreview | Pointer drag with capture, 3 px threshold, cancel, floating preview | Bottom View drag with a long-press proxy; `dock/drag.rs` | gap: DockArea cannot do "row of equal columns" (ADR-0047) |
| createAutoScroll | Scroll near an edge while dragging | `autoscroll.rs` (`mod autoscroll;` in nsh-base's lib.rs: private, editor and rich editor only; 16 ms period, 16 pt inner zone, 12 to 64 pt per period) | gap if a list drag needs it: ask nsh to expose it |
| createResize / bindRepeat | Resize from an edge; repeat while held | `resizable/resize_handle.rs`: live resize only | gap: Column Header resize is a guide line, width on release (ADR-0027), splitters need double press |
| createSwipeActions, createArea, createSpans, createViewport, createConnect, gestures, bindScrollPicker | Mobile/canvas gestures | Not needed (desktop, Cloud PC target) | not applicable |

## Trees, motion, preferences

| ui-sdk behavior | What it does | In nsh | Status |
|---|---|---|---|
| createTreeCollection, visibleTreeRows, treeCheckedStates | Tree nodes, visible rows, checked/mixed across a tree | `tree.rs` (`Tree`, one `selected`) | gap: no ticks, no drag source/target on rows (sidebar tree stays hand-written) |
| bindPanel, animateIn/Out | Panel height, focus on open/close, exit animation | `collapsible.rs`, `accordion.rs` | nsh-base. No layout shift on hover or tab switch |
| createPreference, createColorScheme, storage | Hold and save a choice | log_core prefs, Settings (one global layer), Themes | own |
| announce, prepareAnnouncements | Screen reader messages | `nsh_core::element::announce_for_accessibility(msg)` (also a method on the module). nsh-base uses it in `listbox.rs` (the highlighted title while the field keeps focus) and `toast/root.rs` (`announce_once`). log_nsh's status bar note is a polite announcement (`shell/status_bar.rs`); tab and switch labels are for screen readers | nsh-core. Use it for a result with no focus change (a reorder, a Drop, an agent change) |

## Changes and history

| ui-sdk behavior | What it does | In nsh | Status |
|---|---|---|---|
| createChange, details.reason, source, cancel() | A change asks permission first; has a reason and a source; the app can refuse it | Commands with args, Undo; ADR-0025 status bar names the agent and what it did, with Undo | own. The model fits: give every Undo entry a reason and a source |
| createUndoStack, createHistory | Snapshots; undo only one source's changes | Undo ("undo, not confirm"); `get_state` field `undo` says what ⌘Z takes back | own. Open question from ui-sdk: undo only the agent's changes |
| stageChanges | Try values on real controls, then revert | "Apply to my view" (copies an Agent Tab's Filter, Search, columns) | related, different |
| observe / withSource | Stream of every change with its source | not present as a stream; `get_state` is a snapshot | candidate, see agent-ready.md |

## Using this table

Before writing a behavior by hand, find its row. If it says **nsh-base**, read the module doc at the top of that file and use it. If **not verified**, look in `nsh-base/src/` first and fix the row in the same change. If **gap** or **own**, the reason is in ADR-0047 or the ADR named; add to it rather than silently diverging.
