# 15: Cards of the right dock

**Type:** AFK. **Status:** done 2026-12-22. From the review of 2026-12-22 (`../reviews/`).

Blocked by: 11.

- [x] The column's accordion is written twice (`fisland-*` in `filter/panel.rs`, `sisland-*` in `right_dock.rs`): one component, the Filter's look
- [x] Cards are `rounded_lg`; `card` takes a compact, unpadded form
- [x] `color_mark`, `drop_line` and `drag_card` in the kit (3 to 4 copies each)
- [x] Captions are `cap`; hand-made badges and dots use `dot`

The first build of `accordion_card` could not be opened: nsh-base's trigger finds no item when it is alone in a `dynamic` of its own. The views tests caught it; the reason is in `kit/cards.rs`.
