## 1. Prerequisites

- [x] 1.1 Check whether `main-view-scope` is in main; if not, build without the `[scope]` part (not written on copy, "not supported in this version" on paste) behind one switch to turn on later — _it landed in main (merge 046b64ab); main merged here, the switch removed, `[scope]` is live_
- [x] 1.2 Settle Open Question 6: the Filter is kept across restarts (ADR-0040); CONTEXT.md updated on this branch

## 2. Model and text (log_core::view_settings)

- [x] 2.1 Add `toml` to `log_core`; add `ViewSettings` (version, format, parts, scope, filter + time, search + colors, highlight lines + template, hidden columns, unknown keys) reusing `filter::ColumnFilter` and Value State (ADR-0024)
- [x] 2.2 `to_text`: header comment, `[view]`, one table per ticked non-empty part, keys `show`/`hide`/`show_contains`/`hide_contains`, Off values and SOURCE left out
- [x] 2.3 `from_text`: clean-up (fences, `> ` quotes, NBSP, zero-width, smart quotes), limits (64 KiB, 64 columns, 500 values, 200 rules, 1,000 / 4,000 chars, NUL), version check, unknown keys collected
- [x] 2.4 `plan(current, pasted, choices, columns)`: per part Replace/Add, before → after lines, skipped (column missing, too many values, unreadable time, regex error), "not seen yet" values, state conflicts, format note
- [x] 2.5 Unit tests: round trip of every part; text mangled by chat reads back; each limit refuses; newer version refuses; unknown table listed and ignored; Add with conflicting states; columns matched case-insensitively

## 3. Copy (log_nsh)

- [x] 3.1 "Copy View Settings…" sheet: a tick per non-empty part (remembered), live preview, size and the 4,000-character warning, Copy
- [x] 3.2 One empty-place right-click menu for every Side Panel of a log tab (Scope, Filter, Highlights, Columns): "Copy <panel> as View Settings", "Copy View Settings…", "Paste View Settings…"; in Highlights below its existing Copy all / Paste items and a separator — _all four panels, tested in `tests/view_settings.rs`_settings.rs`); the Scope panel does not exist yet (1.1)_
- [x] 3.3 Commands "View: Copy View Settings…", "View: Paste View Settings…" and one-part "View: Copy Scope/Filter/Search/Highlights/Columns as View Settings"; toast; leave Highlights "Copy all" as is
- [x] 3.4 Highlights part writes rules with `hl_template::to_clipboard_text` per rule, `off` prefix for switched-off rules, the followed Template's name

## 4. Paste (log_nsh)

- [x] 4.1 ⌘V on the Main View and Bottom View rows (not in text fields): read the clipboard, open the sheet only for View Settings Text; "Paste View Settings…" in the Side Panel menu and the Command Palette with the "no view settings" message
- [x] 4.2 Paste sheet: rows per part with tick and Replace/Add (defaults: Scope Add, Filter Replace, Search Replace only, Highlights Add, Columns Add), before → after text, skipped list, not understood, format note, escaped control/bidi characters
- [x] 4.3 Apply as one Undo step covering Scope, Filter, Time Range, Search (+ chosen Phrase colors), Highlights (+ Template link) and columns; toast with skipped count and Undo; Search History entry; open the Bottom View when needed
- [x] 4.4 Highlights: read lines with `from_clipboard_text` against the view's columns; Add via `merge_pasted`; follow the named Template when the result equals it; otherwise own list (●) and pre-fill "Save as new template"
- [x] 4.5 Pasted regexes built with the Search `size_limit` and a `dfa_size_limit`; refusals skip the part with the error
- [x] 4.6 Toast action "Save as Saved Scope…" when the Scope part was applied (opens the Scope section's save field) — _done: the toast has Undo and "Save as Saved Scope…" side by side (`ToastButton::UndoAnd`); it opens the Scope panel with its name field_

## 5. MCP

- [x] 5.1 `get_view_settings` (read level): text + JSON for `space` and `parts`
- [x] 5.2 `apply_view_settings` (no Allow control): same parse, limits and plan; every part onto the Log Space, Highlights into its own list (not the Agent Tab); one Undo step and toast; `dry_run`; never creates or changes Templates or Saved Scopes (as a user's paste)
- [x] 5.3 Tests for both tools: dry run changes nothing, apply works with Allow control off, Highlights land in the Log Space's list, Undo restores

## 6. Docs

- [x] 6.1 CONTEXT.md: add **View Settings Text** (and its _Avoid_: share link, preset, profile); mention Copy/Paste View Settings under Log Space and Highlight Rule
- [x] 6.2 Mark ADR-0043 Accepted when the change is implemented
- [x] 6.3 Related tests only (`cargo test --test <name>` for the new view_settings tests and the MCP tests); GUI smoke: copy from one Log Space, paste in another of a different format, check the sheet and Undo — _tests run and pass (`view_settings` unit + headless, `mcp_server`, `mcp_agent_group`, `filter_highlights`, `columns`, `palette`, `scope_menu`, `scope_default`, `log_space_persistence`); GUI smoke on the running app 2026-12-20: Copy, Paste sheet, Apply and ⌘Z across two Log Spaces, driven over MCP and by hand_
