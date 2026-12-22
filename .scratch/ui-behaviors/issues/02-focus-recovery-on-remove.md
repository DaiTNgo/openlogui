# 02: Focus goes to a neighbor when a row is removed or undone

**Type:** AFK. **Status:** needs-triage. **Blocked by:** None.

When the focused row of a list is removed (× on a Highlight Rule or Bookmark, removing a Filter value, Undo of an add), nothing sends focus to a neighbor. Only nsh-base's `Toolbar` does this (`roving.rs`: the next enabled item, else the one before). Searched nsh-base 0.10.1 and log_nsh on 2026-12-22: no generic recovery in either. On the keyboard the user loses their place and Tab starts again from the top of the window.

ui-sdk's rule (createFocusRecovery): when the focused item leaves, walk the stable order from its place; the next one still there first, else the previous, else let focus go.

- [ ] Find where focus goes today after × and after Undo in: Highlight Rules, Bookmarks, Filter values, Devices list, Terminal Commands list. Write the table in this ticket.
- [ ] One helper (in `kit/`, or asked of nsh if nsh-base should own it) that takes the removed row's key and the list's order and focuses the next row still there, else the previous, else nothing.
- [ ] Use it in each list above. Order comes from the list's state, not from the DOM-like element order.
- [ ] Undo of a remove puts focus back on the returned row.
- [ ] Test: remove first, middle, last, only row; each ends on the expected row or none.

Related: ticket 01 (a moved row keeps focus), ADR-0049 (a Filter value that changes place while focused).
