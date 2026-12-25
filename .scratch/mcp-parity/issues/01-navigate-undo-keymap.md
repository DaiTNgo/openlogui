# 01: Navigate steps, Undo, Keymap ids with no Command

**Type:** AFK. **Status:** done on a branch, not tested (2026-12-25). **Blocked by:** None.

The user steps through matches, undoes, and has Keymap actions an agent cannot reach.

- [x] `search.next_match` / `search.prev_match`: register `search::step(cx, fwd)` (search.rs:568, already takes a `Ctx`); bind Keymap NextMatch/PrevMatch. Returns the selected row and "n of m".
- [x] `focus_find.next` / `focus_find.prev`: focus_pane.rs:1006 `find_step`.
- [x] `navigate.next_marker` / `navigate.prev_marker` (Keymap GoNextMarker/GoPrevMarker).
- [x] `edit.undo`: `w.undo()` (state.rs:1388, ⌘Z marks.rs:1312), returns what it undid; the toast's action button (status_bar.rs:242/:254) as `status_bar.act`. `apply_view_settings` and agent changes promise Undo: an agent must be able to use it too.
- [x] Keymap commands with no palette Command: ToggleFilter, ToggleSyntaxColor, ToggleValueColors, ToggleHistogram, ToggleMinimap, ShowHighlights, ColorSelection, GoToLine, Zoom in/out/reset, density (Compact/Comfortable/UltraCompact), OpenInFull, ClearFile, ToggleSidebar, UnpinAllColumns, LoadDemo. Each gets a Command (with `on` for toggles) or a line in the allow-list of 16 saying why not.
- [x] Search History: `search.use_history {index}`, `search.remove_history {index}`, `search.clear_history` (history.rs:371/:391/:412); same for Focus Find history.
- [x] Column width: `columns.set_width {column, px}` and `columns.auto_fit {column}` (col_resize.rs:256).

## Comments

**2026-12-25:** every box was already in the code (`search/cmds.rs`, `search/history.rs`, `view/cmds.rs`, `shell/cmds.rs`); checked by reading. Added: a test, `tests/terminal_commands/agent_reads_view.rs`.

- Keymap ids: every command the Keymap still has runs a Command (`agent_commands.rs` fails otherwise), so no allow-list line is needed. Of those named above that are no longer in the Keymap: ToggleFilter is `filter.pause` `{on}`, GoToLine `navigate.go_to_row`, density, ToggleSyntaxColor and ToggleValueColors `settings.set`, OpenInFull `live.open_in_full`, ClearFile `live.clear`. UnpinAllColumns, ToggleHistogram, ToggleMinimap and LoadDemo have no command in log_nsh.
- The sidebar and panel Commands switch and take no `on`: `get_state` `docks` says how they are.
- `columns.set_width`, `columns.auto_fit`, `focus_find.*` and the histories act on the tab on screen only, as the user does.
