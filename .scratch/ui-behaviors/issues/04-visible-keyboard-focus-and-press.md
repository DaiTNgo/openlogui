# 04: Keyboard focus that can be seen, and a pressed state

**Type:** HITL (the look), then AFK. **Status:** needs-triage. **Blocked by:** None. Review of 2026-12-22.

Design Guides: every focusable control shows a high-contrast ring for `focus-visible:`, and an immediate `active:` state.

- `.focus_visible(..)` is used 11 times, all in `kit/`, 0 in screens. Almost all set `bg(theme().accent)`, a quiet ground close to the hover one, so focus looks like the pointer being there.
- Bare pressable views (`pressable`, `row_btn`, `box_btn` and `view().on_press`) are Tab stops with no focus style. No default ring was found in nsh-core or the macOS and Windows backends: confirm in the app.
- `.active(..)` as a style: 0 uses. A press shows nothing until its result does.

- [ ] Decide the ring once (the `ring` token exists), drawn without moving layout, in light and dark
- [ ] It sits in the kit builders, including `pressable()`; screens add nothing
- [ ] A pressed ground in the same builders
- [ ] Screenshots with Tab on: icon button, action button, list row, tab, segment
