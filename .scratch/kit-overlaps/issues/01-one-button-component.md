# 01: One Button component

**Type:** AFK. **Status:** done 2026-12-22. From the review of 2026-12-22, rewritten the same day: one component with props (`../README.md`).

`Btn` and `IconBtn` (`kit/buttons.rs`) are two structs on the same nsh-base `Button`, and both already draw "icon and word" (`Btn::icon`, `IconBtn::word`). The links and the toggles write that button again. One struct, `Btn`. Its props, their defaults and what each old call becomes: `../api.md`, "Button".

- [x] `btn(label, id)` and `ibtn(icon, label, id)` both return `Btn`, so most of their about 176 calls stay as they are. `ibtn` keeps asking for a label: an icon alone needs a name for its tooltip and for screen readers
- [x] Props and renames as `../api.md` says (names after Fluent UI v9). `.enabled` to `.disabled` turns the condition around: check each caller
- [x] `checked(..)` says its state to screen readers in one way. Today `IconBtn`, `bar_btn` and `mark_btn` say `selected` (nsh-base `Button`), `soft_toggle` and `choice_chip` say `pressed` (nsh-base `Toggle`). WAI-ARIA has `pressed` for a button that is on or off: build on `Toggle` when `checked` is set, if it can carry popup, focus and disabled too
- [x] A size does not change the color: today `Regular` (then `Medium`) has a darker edge and text than the other sizes (`Btn::paint`)
- [x] `more_btn`, `chevron_btn` and a new `link_btn` are presets that return `Btn`; `btn_face` and `note_btn` are checked: a prop if it is small, else they stay
- [x] The Widget Book shows Button as one group: appearance by tone, sizes, states
- [x] `tests/views/kit_buttons.rs` checks `Btn::build` in place of the old names

Callers are not moved here, except where a signature changes.
