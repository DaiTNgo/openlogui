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

- [x] A test over the built-in themes: the focus color is at least 3:1 on `background`, `sidebar`, `muted` and the selected row's ground
- [x] `focus_visible` with a ground is gone from `src/`, outside the Widget Book; a guard test keeps it so
- [x] A headless test: a pressed icon button, action button and list row change their ground, a disabled one does not
- [x] Nothing moves when the focus comes or goes
- [x] The Widget Book shows the focus and the pressed look
- [ ] Screenshots with Tab on, light and dark: icon button, action button, filled button, list row at a scroll edge, tab, segment, field
- [x] The two rows (Keyboard focus, Pressed) of the States table in `docs/design-system.md` say the new look

## Comments

**2026-12-25: written, nothing compiled or run.** The code, the tests and the Widget Book samples are on `claude/focus-ring-and-pressed-099307`. The open boxes wait for a run.

- Kit: `focus_ring`, `focus_ring_inside` and the pressed ground of `hover_bg` / `hover_soft` in `kit/buttons.rs`; `alpha::PRESSED_OVERLAY` 0.22. `hover_only` is for a box not pressed itself. `peek.rs` and `details.rs` use the kit's ring.
- Tests: `tests/views/focus_and_press.rs` (contrast, guard, press, ring and layout). Outside cargo, a script found the least contrast of `primary` in all built-in variants to be 3.18 (a Gruvbox Dark variant, on `primary-row`), and no `focus_visible` with a ground left in `src/`.
- Not as decided, on purpose: the ring is inside the edge for rows of lists and menus (they touch, the next row's ground would cover it), and for split and cut buttons (their box clips), in `background` on a filled one.
- A mouse press marks every view under the pointer (like `:active` in CSS), so a button inside a row that can be pressed shows the row pressed too. Look at it in the app.
- Not covered, outside this ticket's files: no ring on the bar in `inspector/band.rs` and the rows in `marks/bookmarks.rs`; neither ring nor pressed look on the tabs (`shell/tab_bar.rs`, `shell/bottom_tabs.rs`) and the rows of `settings/keymap_page.rs`; `devices/settings/route.rs` has a focus ground of its own (`focus:bg-accent`). In the kit, a select's trigger has no pressed look, and Space on a labelled switch or checkbox shows none. The screenshot box asks for a tab: that needs the change in `shell/` first.

To run, from `crates/log_nsh`: `../../scripts/agent-cargo.sh cargo nextest run --test views focus_and_press kit_buttons widget_book props_only no_own_looks no_literals text_fits patterns_peek patterns_details`, then the screenshots.

**2026-12-25, after the merge of the four branches:** compiled, and `focus_and_press` passes. Left: the screenshots.

**2026-12-25, tabs and the Keymap page:** the tabs of the tab bar, the Agent Group chip, the tabs of the Bottom View and the rows of the Keymap page have the ring (inside the edge: they touch) and the pressed ground. `tabs_and_the_rows_of_the_keymap_page_have_both_looks` holds it, the Agent Group chip aside.
