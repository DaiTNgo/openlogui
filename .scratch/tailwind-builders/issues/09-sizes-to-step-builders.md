# 09: Component sizes through step builders, drop `size`

**What to build:** Every `px(size::X)` becomes a step: on the grid already: BTN_XS 20 → `_5`, BTN 24 → `_6`, SMALL_BAR_H 28 → `_7`, TAB_BAR_H 32 → `_8`, BOTTOM_ROW_H 36 → `_9`, BAR_H 44 → `_11`, ICON_XS 10 → `_2p5`, ICON_SM 12 → `_3`, ICON 14 → `_3p5`, ICON_LG 16 → `_4`, SWITCH_*, SCROLL_TRACK 12, RULER_W 14. Off the grid, snap: ROW_H 26 → `_6` or `_7` (100 uses), BTN_SM 22 → `_5` or `_6` (77), COL_HEADER_H 26, FIELD_H 30 → `_7` or `_8`, TITLE_BAR_H 34, BADGE_H 18, BOTTOM_TAB_H 29 → `_7`, DOT 7, ICON_BEARING 1.5.

**Blocked by:** None (do it with or after 07: presets add line heights that interact with row heights)

**Status:** ready-for-agent

Rule (owner, 2026-12-20): no hard-coded values; the only literals left are negative offsets with `// token-ok: negative offset`. Use the `nsh-core` builders as they are; do not add constants. Research and counts: tickets 01 to 04. Parallel-agent rule: code and commit only, the owner runs tests.

- [ ] No `px(size::` left; `size` removed from `kit.rs`
- [ ] The helpers that take a bare `f32` (`icon(path, size)`, `dot`, `box_btn`, `inner_box_btn`, `checkbox`, `more_dots`: 144 sites) take a builder-sized value or a `Length` from a step, with no literal
- [ ] `estimated_item_size(px(size::ROW_H))` (virtual list, no builder) and the row-height math (`h / ROW_H`, `count * ROW_H`) read one place: the row's step value, not a repeated literal
- [ ] Screen check of the layout-shift surfaces tuned in `.scratch/ui-tokens-layout-shift/` (Bottom View tab row, status bar, view bar, docks, Main View): no new shift when hovering or switching tabs. Choose the other adjacent step where one shifts
