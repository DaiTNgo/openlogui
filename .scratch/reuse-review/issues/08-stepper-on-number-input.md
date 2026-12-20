# 08: Settings number stepper on `NumberInput`

**Type:** AFK. **Status:** resolved (on branch, not built or tested). **Blocked by:** None.

settings.rs:403-450 hand-builds −/+ buttons, clamp, "at limit" opacity and a field. `nsh_base::NumberInput` (number_input.rs:17: min/max/step, `controls_right`, `decrement_button`/`increment_button` slots, `suffix`).

Gap: no wheel stepping in NumberInput; keep the app's `on_wheel` as a wrapper and note it.

- [x] Number prefs with a step (Data Font Size) on NumberInput (`stepper_number` in settings.rs); look from `input_style` and the −/+ slots; wheel kept as the row's `on_wheel`
- [ ] Looks the same, wheel steps, `tests/views/settings.rs:187-192` still pass (not built or tested)
- Optional, weaker: Device port/keepalive fields (devices/settings 590/606/952/988/993/1215/1836) only if the form's validation messages stay.

## Comments

- Only keys with a `prefs::step` (today only Data Font Size) use NumberInput. Ports and Time Gap have no −/+ and show grouped numbers (`5,037`) that NumberInput's number mask would refuse; they keep the plain input.
- Behavior difference: NumberInput holds a typed number to min/max on Enter/blur instead of the app's red "bad" edge, so the stepper number never shows the error edge. Typing reports on the way (`1` before `16`); `on_change` only stores values in range.
- The tests press `set-dataFontSize-plus/minus`, which are now ids on the drawn face inside NumberInput's own button; the press must bubble to it. Check when tests run.
- Unverified API use: `.font_family` in the `input_style` closure, `.min(f64)`/`.max(f64)` on the builder, `.test_id` on the component. Port/keepalive device fields (optional) not touched.
