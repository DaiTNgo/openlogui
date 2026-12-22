# 03: Bookmarks: remove, edit, move, export

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

Agents can make Bookmarks but not change or remove them.

- [ ] `bookmark.remove {id}` (bookmarks.rs:353, marks.rs:725), with Undo like the user's.
- [ ] `bookmark.remove_line {id, row}` and remove a "gone" line (bookmarks.rs:211/:239).
- [ ] `bookmark.set_note {id, note}` (bookmarks.rs:300).
- [ ] `bookmark.move {id, list, index?}`: to another list (marks.rs:719) and reorder (bookmarks.rs:290).
- [ ] `bookmark.set_target {id}`: the "+ Add lines" target (bookmarks.rs:342).
- [ ] `bookmark.export {list, format: markdown|png, path}` (marks.rs:1124 `export_bookmarks`, bookmarks_image.rs).
- [ ] Read: list names, open list, order, card time/Δt, the target and `last` (bookmarks.rs:512, marks.rs:321) in `include: ["bookmarks"]`; kept bookmarks of unloaded Log Spaces (kept_bookmarks.rs).
