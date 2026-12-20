# 05: Segmented choices on `RadioGroup`

**Type:** AFK. **Status:** resolved (on branch, not built or tested). **Blocked by:** None.

Same widget, written 4 times, none with keys or checked state:
- kit.rs:1027 `segment_bar` + :1039 `segment_btn` (1 caller: view_share.rs:720)
- picker_ui.rs:652 `seg` (9 calls: picker_ui 834/839/1154/1340/1354, live/picker 883/1003/1022, live/edit 776); `go_button` (:673) is a hand button next to kit
- devices/settings.rs:373 `segments` / :379 `segments_of` (~10 calls, jump_new.rs:99); fakes `accessibility_state.disabled`
- settings.rs:610 `Kind::Choice` inline copy
- `soft_toggle` used as a radio: patterns_tab:1006-1007, live/logcat_advanced_ui:338/346, compare/picker:395

nsh-base `RadioGroup` + `Radio` (radio.rs:124 axis/label; :19 `checked`, `disabled`). (`ToggleGroup` would also do; RadioGroup says "one of".)

- [x] One `kit::segments(..)` on RadioGroup, with a disabled item (`Seg::disabled`); picker_ui `seg`, devices `segments`/`segments_of`, view_share, settings `Kind::Choice` use it; `segment_bar`/`segment_btn` and the inline copies are deleted. (`seg` and `segments` stay as thin adapters that keep their callers unchanged.)
- [ ] The `soft_toggle` radio sites (patterns_tab:1006-1007, logcat_advanced_ui:338/346, compare/picker:395) still use `soft_toggle`: their look is the soft primary-tinted chip with hover, not the segment track. Needs a `soft_choice` on `RadioGroup` in the same style; left out rather than guessed unbuilt.
- [ ] Arrow keys move the choice; same look, no layout shift (code done, needs a run and screenshots)

## Comments

- Not built or tested. Things to check first when it compiles: `radio().checked(closure)` takes a reactive closure (used for the Settings Choice, which reads prefs when drawing); `ComponentBuilder::accessibility_label` on `radio()` / `radio_group()`; `.tooltip(..)` on the cell view.
- Look differences to compare in screenshots: the picker `seg` used `TIGHT_PAD` (9 pt), `rounded_md` segments and a `muted` ground; all now use the kit's `sp::LG` (10 pt), `rounded_sm`, no ground when off. Device Settings keeps `BTN` height and 12 pt padding (`SegSize::Regular`) but its segments are `rounded_sm` now, and the track is a row with no tooltip change. Segment gap is `p_0p5` everywhere (Settings Choice had none).
- Disabled segments (Connect with) are now skipped by the arrow keys and read "…, not built yet" to screen readers; the greyed look and tooltip are unchanged.
- Every group is labelled "Choice" (paste mode: "Paste mode"); better names per site can come with the screenshots.
