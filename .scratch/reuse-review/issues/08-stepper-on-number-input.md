# 08: Settings number stepper on `NumberInput`

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

settings.rs:403-450 hand-builds −/+ buttons, clamp, "at limit" opacity and a field. `nsh_base::NumberInput` (number_input.rs:17: min/max/step, `controls_right`, `decrement_button`/`increment_button` slots, `suffix`).

Gap: no wheel stepping in NumberInput; keep the app's `on_wheel` as a wrapper and note it.

- [ ] Number prefs on NumberInput; same look; wheel still steps
- Optional, weaker: Device port/keepalive fields (devices/settings 590/606/952/988/993/1215/1836) only if the form's validation messages stay.
