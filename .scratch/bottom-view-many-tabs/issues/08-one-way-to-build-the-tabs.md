# 08: The tabs of a group are built in one place

Status: done
Type: refactor
Blocked by: 06, 07

- **Built twice (Medium).** `tab_row` (a column) and `group_tabs` (a group's own window) both go through the Focus Tabs and the lists, call `drawn_anew` and wrap the open one in `in_strip`. They differ in the press, the grip and the context menu. This work had to change both each time. One `focus_tabs` and one `list_tabs`, given what to add to tab `i`.
- **Size (Low, R15).** `bottom_view.rs` is about 970 lines (760 before this work); a role file splits near 600. The tab row (from `strip` to `head`) goes to `shell/bottom_tabs.rs`.
- `list_label` spells the id that `list_id` gives: use `list_id`.

First move, then merge, in two commits, so the second can be read.

- [x] No change to be seen; the `bottom_*` tests pass unchanged

## Comments

2026-12-25: `bottom_view.rs` is 264 lines, `bottom_tabs.rs` 757: over the 600 of R15, all of it the tab row.
