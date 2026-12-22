# 01: Reorder by keyboard, with an announcement

**Type:** AFK. **Status:** needs-triage. **Blocked by:** None.

Bookmarks cards (⋮⋮ "Drag to reorder", `marks/bookmarks.rs:288`) and Highlight Rules ("Drag to reorder: the rule on top wins", `shell/right_dock.rs:1152`) reorder by pointer only. The only other way is the `index` argument of the Bookmark Command (`view/cmds.rs:639`, `:703`), which is for agents. A user on the keyboard cannot reorder, and nothing is announced to a screen reader when a drag drops. Order matters here: the rule on top wins.

ui-sdk's rule (createReorder): every reorder is possible by pointer and by keyboard, and says what happened.

- [ ] Pick the keys following a widely adopted standard (memory: follow widely adopted standards; WAI-ARIA APG fixes none for reorder, so check what Finder, VS Code and Windows Explorer do) and record them in the ticket and CONTEXT.md. Per-OS words stay per-OS.
- [ ] Highlight Rules list and Bookmarks list: move the focused row up or down with those keys; the row keeps focus after it moves.
- [ ] After every reorder (key or drop) call `announce_for_accessibility` (`nsh_core::element`) with the row's name and new place ("Rule 3 of 7").
- [ ] The move is one change with Undo, as the drag is today.
- [ ] Filter values (ADR-0049) and Bottom View tabs (ADR-0034): list here if they reorder; leave out if they do not.
- [ ] Test: moving the first row down twice gives the order a drag would; announce text checked.

Not here: drag UX (ADR-0034 stays), a new reorder component. Check first whether nsh-base gains one (ADR-0047 item 4: a gap is asked of nsh).
