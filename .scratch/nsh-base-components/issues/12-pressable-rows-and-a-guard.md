# 12: Pressable rows and boxes, and a guard against new bare buttons

**Type:** AFK. **Status:** ready-for-human (done 2026-12-22 on `claude/kit-leftovers`). **Blocked by:** 10. From the review of 2026-12-22.

`kit::pressable`, `row_btn`, `box_btn`, `inner_box_btn`, `list_row_on` are a look on `view()`, not nsh-base `Button`
(about 126 uses outside `kit/`). About 97 more `.on_press` outside `kit/` start from a bare `view()`; some are right
(a press swallowed by a card, the grid). `tests/views/kit_buttons.rs` only checks the kit and bare switches.

What is lost is smaller than it looks: nsh already lets Tab reach a pressable view, and on macOS reads it as a button
(`nsh-platform-macos` `access.rs` `base_role`; Windows not checked). Missing: `disabled`, `selected`, `expanded`,
`has_popup`, and `focus_visible` styling.

- [x] Icon boxes (`box_btn`, `inner_box_btn`) render nsh-base `Button`; rows that are selected or open a menu say so
- [x] Rows of the log grid stay as they are (ADR-0047 exception)
- [x] A per-file ratchet, as `no_literals.rs` does, on `view()….on_press(` outside `kit/`: the count can only go down

## Result, 2026-12-22

`box_btn` was no button: both uses are what is drawn inside a button nsh-base makes itself (a `NumberInput` step, a `Menu` trigger, which says "has popup"). It is `btn_face` now, and its doc says so; an nsh-base `Button` there would be a button in a button.

Every `row_btn` / `pressable` / `list_row_on` row was read. Those that are chosen in a list, fold something or open a menu say so (`says_selected`, `says_popup`, `disclosure_trigger` in `kit/buttons.rs`; `list_row_on` says it by itself). The log grid's rows stay as they are (ADR-0047). The ratchet is `tests/views/no_own_looks.rs`.
