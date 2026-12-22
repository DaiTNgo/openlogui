# 08: Bottom View groups and Focus Tab rows

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

- [ ] `bottom_view.move {tab: bookmarks|focus|patterns|traces, to: left|right|split|window|bottom, group?}` (bottom/mod.rs:497, bottom/view.rs:124/:448/:529/:586/:592). Today `bottom_view.*` covers Inspector and Terminal only.
- [ ] `focus_tab.duplicate {number}` (focus_pane.rs:816/:669).
- [ ] `focus_pane.toggle_search_highlight` state readable (focus_pane.rs:539).
- [ ] Read a Focus Tab's rows: `read_rows {focus_tab: n}` with the Tab's own lines (Search ∧ Filter ∧ Focus Find, traces kept together, focus_pane.rs:214 `with_traces`). `search_rows filtered` only comes near.
- [ ] Read the Bottom View layout (columns, groups, detached windows) in `get_state.docks.bottom`.
