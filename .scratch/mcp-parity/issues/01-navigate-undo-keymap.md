# 01: Navigate steps, Undo, Keymap ids with no Command

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

The user steps through matches, undoes, and has Keymap actions an agent cannot reach.

- [ ] `search.next_match` / `search.prev_match`: register `search::step(cx, fwd)` (search.rs:568, already takes a `Ctx`); bind Keymap NextMatch/PrevMatch. Returns the selected row and "n of m".
- [ ] `focus_find.next` / `focus_find.prev`: focus_pane.rs:1006 `find_step`.
- [ ] `navigate.next_marker` / `navigate.prev_marker` (Keymap GoNextMarker/GoPrevMarker).
- [ ] `edit.undo`: `w.undo()` (state.rs:1388, ⌘Z marks.rs:1312), returns what it undid; the toast's action button (status_bar.rs:242/:254) as `status_bar.act`. `apply_view_settings` and agent changes promise Undo: an agent must be able to use it too.
- [ ] Keymap commands with no palette Command: ToggleFilter, ToggleSyntaxColor, ToggleValueColors, ToggleHistogram, ToggleMinimap, ShowHighlights, ColorSelection, GoToLine, Zoom in/out/reset, density (Compact/Comfortable/UltraCompact), OpenInFull, ClearFile, ToggleSidebar, UnpinAllColumns, LoadDemo. Each gets a Command (with `on` for toggles) or a line in the allow-list of 16 saying why not.
- [ ] Search History: `search.use_history {index}`, `search.remove_history {index}`, `search.clear_history` (history.rs:371/:391/:412); same for Focus Find history.
- [ ] Column width: `columns.set_width {column, px}` and `columns.auto_fit {column}` (col_resize.rs:256).
