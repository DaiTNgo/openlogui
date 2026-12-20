# 05: Segmented choices on `RadioGroup`

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

Same widget, written 4 times, none with keys or checked state:
- kit.rs:1027 `segment_bar` + :1039 `segment_btn` (1 caller: view_share.rs:720)
- picker_ui.rs:652 `seg` (9 calls: picker_ui 834/839/1154/1340/1354, live/picker 883/1003/1022, live/edit 776); `go_button` (:673) is a hand button next to kit
- devices/settings.rs:373 `segments` / :379 `segments_of` (~10 calls, jump_new.rs:99); fakes `accessibility_state.disabled`
- settings.rs:610 `Kind::Choice` inline copy
- `soft_toggle` used as a radio: patterns_tab:1006-1007, live/logcat_advanced_ui:338/346, compare/picker:395

nsh-base `RadioGroup` + `Radio` (radio.rs:124 axis/label; :19 `checked`, `disabled`). (`ToggleGroup` would also do; RadioGroup says "one of".)

- [ ] One `kit::segments(..)` on RadioGroup, with a disabled item; every site above uses it; the copies are deleted
- [ ] Arrow keys move the choice; same look, no layout shift
