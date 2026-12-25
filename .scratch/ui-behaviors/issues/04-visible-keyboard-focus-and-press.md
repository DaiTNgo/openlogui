# 04: Keyboard focus that can be seen, and a pressed state

**Type:** task. **Status:** ready-for-agent. **Blocked by:** None. Review of 2026-12-22.

Design Guides: every focusable control shows a high-contrast ring for `focus-visible:`, and an immediate `active:` state.

- `.focus_visible(..)` is used 11 times, all in `kit/`, 0 in screens. Almost all set `bg(theme().accent)`, a quiet ground close to the hover one, so focus looks like the pointer being there.
- Bare pressable views (`pressable`, `row_btn`, `box_btn` and `view().on_press`) are Tab stops with no focus style. No default ring was found in nsh-core or the macOS and Windows backends: confirm in the app.
- `.active(..)` as a style: 0 uses. A press shows nothing until its result does.

## Measured, 2026-12-25

Contrast in the built-in themes (WCAG 1.4.11 and 2.4.13 ask 3:1), from `assets/themes/*.json`:

| Theme | `accent` on `background` (focus today) | `ring` on `background` | `primary` on `background` | `primary` on `sidebar` |
|---|---|---|---|---|
| log_nsh | 1.20 | 1.99 | 5.97 | 5.61 |
| One Light | 1.28 | 3.23 | 4.64 | 4.06 |
| One Dark | 1.26 | 2.47 | 5.93 | 5.28 |
| Ayu Light | 1.29 | 1.39 | 4.52 | 3.92 |
| Ayu Dark | 1.42 | 2.04 | 9.52 | 8.04 |
| Gruvbox Light | 1.39 | 1.59 | 5.81 | 4.89 |
| Gruvbox Dark | 1.52 | 1.25 | 5.48 | 4.39 |

So neither the ground of today nor the `ring` token will do; `primary` does everywhere: on `muted`, `primary-row`, `primary-soft` and `selected` it is 3.41 or more too (least: Ayu Light on `muted`).

## Decided (by WCAG 2.2 and the Design Guides)

- **Keyboard focus:** an outline of 2 pt in `primary`, 1 pt outside the control, with its corners. No change of ground. An outline takes no layout, and nsh-core draws it inside where a scroll view or a clipped box would cut it (`core/focus_ring.rs`). The 1 pt gap keeps it apart from a filled `Primary` button.
- **Text fields** keep their one edge, in `primary` instead of `ring` while focused; a field with an error keeps `error_edge`.
- **Pressed:** the hover ground, stronger: a new `alpha::PRESSED_OVERLAY` of about twice `HOVER_OVERLAY`, at once and without scaling. On a selected row it lies over the selected ground. A disabled control shows neither hover nor pressed.
- **Only in the kit:** one `focus_ring()` beside `HoverBg` in `kit/buttons.rs`, and the pressed ground inside `hover_bg()` / `hover_soft()`, so `pressable`, `row_btn`, `Btn`, `ListRow`, chips, segments, switches, checkboxes and menu rows have both. The two screens with a focus ground of their own (`focus/patterns/peek.rs`, `focus/patterns/details.rs`) use it too.
- Lines of the log grid are not Tab stops: not in this ticket.

**Watch out:** `Btn` has two boxes, the outer with the look and the inner nsh-base one with the focus: the outline must follow the outer edge. `hover_bg` is also on things that are not pressed themselves (`ListRow::passive`): no pressed ground there. A Zed theme the user imports may have a `primary` under 3:1; not solved here.

- [ ] A test over the built-in themes: the focus color is at least 3:1 on `background`, `sidebar`, `muted` and the selected row's ground
- [ ] `focus_visible` with a ground is gone from `src/`, outside the Widget Book; a guard test keeps it so
- [ ] A headless test: a pressed icon button, action button and list row change their ground, a disabled one does not
- [ ] Nothing moves when the focus comes or goes
- [ ] The Widget Book shows the focus and the pressed look
- [ ] Screenshots with Tab on, light and dark: icon button, action button, filled button, list row at a scroll edge, tab, segment, field
- [ ] The two rows (Keyboard focus, Pressed) of the States table in `docs/design-system.md` say the new look
