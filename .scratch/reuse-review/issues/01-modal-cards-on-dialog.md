# 01: Modal cards on `nsh_base::dialog()`

**Type:** AFK. **Status:** resolved (on branch, not built or tested). **Blocked by:** None.

About 13 overlays build `absolute` + `backdrop()` + `kit::dialog_surface` (kit.rs:1017) by hand, each with its own Escape key and a 30 ms focus `set_timeout`: picker_ui:1405, compare/picker:290, devices/add_dialog:136, follow_browser:225, space_ask:136, view_share:571/633, live/edit:825, live/logcat_edit:145, live/ui:906, theme_ui:342, font_ui:190, palette_ui:922 (registered at lib.rs:389-422). Four cards do not even use `dialog_surface`: compare/picker:314, devices/add_dialog:216, plugins_ui:382, devices/tab:134.

`nsh_base::dialog()` (nsh-base navigation.rs:38) = `modal()` with the Dialog role, its own window layer, `on_cancel` for Escape and backdrop press, focus entering the dialog. No look of its own: the kit keeps the card and backdrop.

- [x] One kit builder `kit::dialog(..)` = `nsh_base::dialog()` + scrim + the card (`kit::dialog_with` when a press on the scrim differs from Escape); the 12 modal overlays use it
- [x] No hand-made Escape handler or focus timer left for these cards (focus: `auto_focus(true)` on the card's field)
- [ ] Same look and position (screenshots before/after), right on WARP
- [ ] 04 may replace the palette/theme/font list inside; do 01 first, the card stays

## Comments

2026-12-21, written on branch `claude/reuse-01-dialog-60b994`, not built or tested:

- `kit::dialog(top, Scrim, cancel, card)` = `nsh_base::dialog()` (animation `None`, `on_cancel`) around a full-window layer with the scrim and the card. `Scrim` carries `strong()` (pickers), `inert()` (live sign-in: a press on the scrim did nothing before), `overlay_id`/`backdrop_id` (test ids kept). The scrim colour is read reactively (the Theme list previews Themes under it).
- Moved: picker_ui, compare/picker, devices/add_dialog (`dialog_with`: Escape = `escape(w)`, scrim press only closes an untouched form), follow_browser, space_ask (both branches), view_share copy + paste (its `backdrop` helper is gone), live/edit, live/logcat_edit, live/ui sign-in, theme_ui, font_ui, palette_ui (its `dialog` card fn is now `card`).
- Focus timers (30 ms) of these cards are now `.auto_focus(true)` on the field (picker, palette, theme, font, space_ask rename, live edit, compare left keyword). Not moved: palette `go_to_time` and devices/tab:207 (inline field, not a card).
- Not a modal, left as they are: plugins_ui `card()` / `pending_card` (an inline confirm in the page, belongs to ticket 03) and devices/tab `card()` (a centered inline card in the tab). The compare picker, Add Device and picker cards keep their own card (`theme().radius`, not `rounded_lg`) so the look does not change; "every card on `dialog_surface`" is therefore not done (a look decision, not an nsh gap).
- Open, needs the app: (1) screenshots before/after, on WARP; (2) Esc in the Open picker: `lib.rs:252` still closes it too, and if the Dialog takes Esc first the same press may also clear the Line Selection: if so, drop the `pk.open` branch there; (3) the card and scrim must fill the window inside the Dialog layer (no `w_full` is set on the Dialog); (4) `auto_focus` really focuses on mount inside the Dialog (else restore a timer); (5) nested Esc (picker -> Follow a browser; Add Device -> route menu) closes only the top one; (6) tests that press Escape or find `*-backdrop` ids.
