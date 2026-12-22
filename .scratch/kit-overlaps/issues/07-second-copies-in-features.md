# 07: Second copies in features

**Type:** AFK. **Status:** needs-triage. From the review of 2026-12-22 (`../README.md`).

Blocked by: 02, 03.

- [ ] `devices/files/dialogs.rs` `ask_box` is a dialog on `card()` with its own width: `dialog_card`
- [ ] `devices/logcat_advanced.rs` `arow` is `labelled_row` aligned to the top: a setting of `labelled_row`
- [ ] `view/bar.rs` `field_btn` / `arrow_btn` draw a button by hand for `↑ ↓ ↵`: Button with a Lucide arrow, or `mono`
- [ ] `device_chips` is in `live/edit.rs` and `live/picker.rs`, with the same row of Devices: one function that takes the chosen name and what a press does
- [ ] Wrappers that only rename the kit: `seg` and `orow` (`files/picker/parts.rs`), `segments` / `segments_of` (`devices/settings/fields.rs`), `act` (`live/ui.rs`), `small_btn` (`commands/dock.rs`). `seg` and `segments_of` name every group "Choice" for screen readers: callers should give the real name
- [ ] Cancel and the main button at a dialog's end are put together by hand in several dialogs (`buttons` in `view/share.rs` is one): a `dialog_foot` for that pair
- [ ] The key hint of `shell/start.rs` (`kbd`, plain) and `key_cap` (a box): say when to use which, or use one

Lower the ceilings in `tests/views/no_own_looks.rs`.
