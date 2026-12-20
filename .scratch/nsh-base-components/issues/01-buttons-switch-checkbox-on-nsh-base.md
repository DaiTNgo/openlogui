# 01: Buttons, switch, checkbox and toggle on nsh-base

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None (04 resolved).

`kit.rs` `icon_btn`, `bar_btn`, `text_btn`, `action_btn_state`, `soft_toggle`, `switch`, `checkbox` are `view().on_press(..)`
with a look. Make each a thin wrapper that renders `nsh_base::Button` / `Switch` / `Checkbox` / `Toggle` and puts our
tokens on it. Call sites do not change.

- [ ] Keyboard focus reaches each control and Space/Enter presses it; disabled, `selected` and `busy` are real states
- [ ] Screen readers get `role`, `selected`, `expanded`, `has_popup` (today 17 lines touch accessibility in 104k)
- [ ] Looks identical (compare screenshots; no layout shift on hover, bottom-no-shift rules)
- [ ] `tests/no_literals.rs` still green; a test finds no bare `.on_press` on a `view()` in `kit.rs` buttons
- [ ] Check the cost on the Main View rows is zero (these controls are not in the row painter)
