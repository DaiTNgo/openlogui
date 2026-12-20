# 01: Modal cards on `nsh_base::dialog()`

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

About 13 overlays build `absolute` + `backdrop()` + `kit::dialog_surface` (kit.rs:1017) by hand, each with its own Escape key and a 30 ms focus `set_timeout`: picker_ui:1405, compare/picker:290, devices/add_dialog:136, follow_browser:225, space_ask:136, view_share:571/633, live/edit:825, live/logcat_edit:145, live/ui:906, theme_ui:342, font_ui:190, palette_ui:922 (registered at lib.rs:389-422). Four cards do not even use `dialog_surface`: compare/picker:314, devices/add_dialog:216, plugins_ui:382, devices/tab:134.

`nsh_base::dialog()` (nsh-base navigation.rs:38) = `modal()` with the Dialog role, its own window layer, `on_cancel` for Escape and backdrop press, focus entering the dialog. No look of its own: the kit keeps the card and backdrop.

- [ ] One kit builder `kit::dialog(..)` = `nsh_base::dialog()` + `dialog_surface`; every site above uses it
- [ ] No hand-made Escape handler or focus timer left for these cards
- [ ] Same look and position (screenshots before/after), right on WARP
- [ ] 04 may replace the palette/theme/font list inside; do 01 first, the card stays
