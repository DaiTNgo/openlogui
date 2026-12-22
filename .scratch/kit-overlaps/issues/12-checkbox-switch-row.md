# 12: Checkbox and Switch as a row

**Type:** AFK. **Status:** done 2026-12-22. From the review of 2026-12-22 (`../reviews/`).

Every pressable tick row sets its own height, padding, corner and hover (11 places).

Blocked by: nothing.

- [x] `checkbox` / `switch` take `size`: Small (inline), Row (26, full row with hover), Large (30, in the picker)
- [x] Callers in `right_dock.rs`, `filter/panel.rs`, `share.rs`, `live/sources.rs`, `live/picker.rs`, `open_picker/local.rs`, `android.rs`, `logcat_edit.rs`, `settings/logcat.rs`, `devices/browser.rs`, `files/dialogs.rs` drop their styles
