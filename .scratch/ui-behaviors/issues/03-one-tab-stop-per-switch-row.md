# 03: One Tab stop per switch or checkbox row

**Type:** AFK. **Status:** ready-for-human (done 2026-12-22 on `claude/kit-components`). **Blocked by:** None. Review of 2026-12-22, read from source, not run.

`kit::switch_in_row` / `checkbox_in_row` make the component inert to the pointer and keep the keyboard on it. The row
around it has `.on_press(..)` and no `.focusable(false)`. nsh-core takes any view with a press handler as a Tab stop
(`core/focus.rs` `tab_neighbor`: `focusable.is_none() && mounted_events().contains(Press)`), so each row should be **two**
stops that do the same thing, and a screen reader meets a button (or, in `settings/row.rs`, a second switch) around the switch.

About 20 call sites: `settings/row.rs`, `shell/right_dock.rs` (columns), `filter/panel.rs` (values), `live/sources.rs`,
`live/picker.rs`, `live/open_picker/local.rs`, `live/logcat_edit.rs`, `live/android.rs`, `devices/{forwards,browser}.rs`,
`devices/settings/{logcat,meta,sign_in}.rs`, `devices/files/dialogs.rs`, `view/share.rs`, `diagnostics/save.rs`,
`formats/editor/telemetry.rs`. A Filter column with 20 values would take 40 Tabs.

- [x] First a headless test: Tab through one such row and count the stops
- [x] (Part of the kit work, see `nsh-base-components/README.md`.) One kit builder makes the row (press, `focusable(false)`, inert component), so call sites cannot get it wrong
- [x] The component keeps the label, checked and disabled state; the row's own role and state go away
- [x] A row outside the kit that pairs `run_of` with `*_in_row` by hand fails a source test

## Result, 2026-12-22

Ticking a value builds the list again and loses the focus: ticket 06.
