# 16: Section headings and labelled rows

**Type:** AFK. **Status:** ready-for-human (done 2026-12-22 on `claude/kit-components`). **Blocked by:** 15. From the review of 2026-12-22 (source read, not run).

- **Headings**: `kit::cap` and `section_cap` (the same thing under two names), `shell/start.rs` `section`, `devices/settings/form.rs` `section_with`, `live/open_picker/local.rs` `head`, `view/share.rs` `sheet_title`, titles by hand in every dialog (`text_sm` + `SEMIBOLD`).
- **Label left, control right**: `files/picker/parts.rs` `orow` and `devices/logcat_advanced.rs` `arow` are one function with label widths 96 and 118; `settings/row.rs` is its large form.
- **Label over field**: `devices/settings/fields.rs`, `devices/settings/forwards.rs`, `formats/editor/page.rs` `label_input` (another label color).

- [x] `kit`: `section_heading` (level, optional action at the end), `dialog_title`, `labelled_row(label, width, control)`, `labelled(label, control)`; `section_cap` is gone
- [x] The section index keeps registering the Device form's sections (`form_index::anchor` stays in `devices/`)
- [x] `start.rs` keeps its rule to the edge as a variant, or loses it: say which
- [x] Test ids unchanged; the related tests pass. The look stays, except where a box above picks one of several

## Result, 2026-12-22

`start.rs` keeps its rule to the edge as its own title; the reason is written there.
