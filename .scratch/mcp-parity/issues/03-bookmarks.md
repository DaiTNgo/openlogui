# 03: Bookmarks: remove, edit, move, export

**Type:** AFK. **Status:** done on a branch, not tested (2026-12-25). **Blocked by:** None.

Agents can make Bookmarks but not change or remove them.

- [x] `bookmark.remove {id}` (bookmarks.rs:353, marks.rs:725), with Undo like the user's.
- [x] `bookmark.remove_line {id, row}` and remove a "gone" line (bookmarks.rs:211/:239).
- [x] `bookmark.set_note {id, note}` (bookmarks.rs:300).
- [x] `bookmark.move {id, list, index?}`: to another list (marks.rs:719) and reorder (bookmarks.rs:290).
- [x] `bookmark.set_target {id}`: the "+ Add lines" target (bookmarks.rs:342).
- [x] `bookmark.export {list, format: markdown|png, path}` (marks.rs:1124 `export_bookmarks`, bookmarks_image.rs).
- [x] Read: list names, open list, order, card time/Δt, the target and `last` (bookmarks.rs:512, marks.rs:321) in `include: ["bookmarks"]`; kept bookmarks of unloaded Log Spaces (kept_bookmarks.rs).

## Comments

**2026-12-25:** All of it was in the code already: the Commands are in `view/cmds.rs` (the Bookmark is named by `bookmark`, not `id`; a line no longer held by `file` and `seq`), each change with Undo but the target and an export; the list is in `get_state` `include: ["bookmarks"]`, and `["kept_bookmarks"]` for Log Spaces not read. Nothing added. `bookmark.export`, a line no longer held and the two reads have no test of their own.
