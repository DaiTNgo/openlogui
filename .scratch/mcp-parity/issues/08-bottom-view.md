# 08: Bottom View groups and Focus Tab rows

**Type:** AFK. **Status:** done on a branch, not tested (2026-12-25). **Blocked by:** None.

- [x] `bottom_view.move {tab: bookmarks|focus|patterns|traces, to: left|right|split|window|bottom, group?}` (bottom/mod.rs:497, bottom/view.rs:124/:448/:529/:586/:592). Today `bottom_view.*` covers Inspector and Terminal only.
- [x] `focus_tab.duplicate {number}` (focus_pane.rs:816/:669).
- [x] `focus_pane.toggle_search_highlight` state readable (focus_pane.rs:539).
- [x] Read a Focus Tab's rows: `read_rows {focus_tab: n}` with the Tab's own lines (Search ∧ Filter ∧ Focus Find, traces kept together, focus_pane.rs:214 `with_traces`). `search_rows filtered` only comes near.
- [x] Read the Bottom View layout (columns, groups, detached windows) in `get_state.docks.bottom`.

## Comments

**2026-12-25:** All of it was in the code already: `bottom/agent.rs`, `view/cmds.rs`, `read_rows` `focus_tab`, `get_state` `docks.bottom.layout` and `docks.bottom.search_highlight`. Added: the description of `group` named a wrong path of `get_state`; tests of `bottom_view.move` and `focus_tab.duplicate` (`tests/terminal_commands/patterns_compare_commands.rs`). A group in a window of its own that is moved left or right goes back to the first column first, as in the app.
