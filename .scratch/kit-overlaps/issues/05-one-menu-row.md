# 05: One base for the menu rows

**Type:** AFK. **Status:** done 2026-12-22. From the review of 2026-12-22 (`../README.md`).

`menu_row`, `menu_check_row` and `menu_choice_row` (`kit/overlay.rs`) each write the row, its hover and its focus again. The first two are `ROW_H` (26), the third `SMALL_BAR_H` (28), so menus have two heights.

- [x] One private base (height, padding, hover, focus, label); the three add only what is theirs
- [x] One height for all, `ROW_H`
- [ ] `menu_check_row` uses the box of ticket 04
- [x] `tip(t)` calls `tip_live(t)`; its body is the same

Left as it was: `menu_check_row` draws its own box, because the checkbox would be a second checkable node inside the menu item.
