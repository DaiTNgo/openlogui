# 14: Chips: choice, removable, status

**Type:** AFK. **Status:** ready-for-human (done 2026-12-22 on `claude/kit-components`). **Blocked by:** 10. From the review of 2026-12-22 (source read, not run).

`kit::chip` is one static look. Drawn again by hand:

- **Choice chip** (a pill that is on or off): `commands/dock.rs` `chip`, `live/edit.rs` `device_chips`, `live/picker.rs` `device_chips` (the last two are the same chip twice; `commands` uses `ring` + `primary_soft`, `live` uses `primary_border` + `selected` for the same "on"). Also the pin pills of `live/console/panel.rs` and the Set button of `commands/tab.rs` (`cmd-set`, opens a menu).
- **Removable chip**: `devices/settings/meta.rs` `chip_pill` + `chip_x` (Tags, Default apps).
- **Action pill**: `live/terminal_panel.rs` `ssh_chip`.
- **Status**: `palette/card.rs` `tag`, "Following" in `live/ui.rs` `follow_chip`; both are `kit::chip` with other padding.
- `commands/dock.rs` `check` draws `kit::checkbox` again; `shell/tab_bar.rs` `busy_mark` draws `kit::dot`.

- [x] `kit`: a choice chip on nsh-base `Toggle` (says on/off, takes arrows where the chips are one choice), a removable chip, `chip` for status
- [x] One "on" look for all choice chips
- [x] The scope chip of `view/bar.rs` uses it, or says why not
- [x] Test ids unchanged; the related tests pass. The look stays, except where a box above picks one of several
