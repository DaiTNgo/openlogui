# 12: Pressable rows and boxes, and a guard against new bare buttons

**Type:** AFK. **Status:** needs-triage. **Blocked by:** 10. From the review of 2026-12-22.

`kit::pressable`, `row_btn`, `box_btn`, `inner_box_btn`, `list_row_on` are a look on `view()`, not nsh-base `Button`
(about 126 uses outside `kit/`). About 97 more `.on_press` outside `kit/` start from a bare `view()`; some are right
(a press swallowed by a card, the grid). `tests/views/kit_buttons.rs` only checks the kit and bare switches.

What is lost is smaller than it looks: nsh already lets Tab reach a pressable view, and on macOS reads it as a button
(`nsh-platform-macos` `access.rs` `base_role`; Windows not checked). Missing: `disabled`, `selected`, `expanded`,
`has_popup`, and `focus_visible` styling.

- [ ] Icon boxes (`box_btn`, `inner_box_btn`) render nsh-base `Button`; rows that are selected or open a menu say so
- [ ] Rows of the log grid stay as they are (ADR-0047 exception)
- [ ] A per-file ratchet, as `no_literals.rs` does, on `view()….on_press(` outside `kit/`: the count can only go down
