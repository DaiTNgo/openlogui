# 11: One list row

**Type:** AFK. **Status:** done 2026-12-22. From the review of 2026-12-22 (`../reviews/`).

About 20 screens draw a pressable row from `view()` or `row_btn()` with their own height, padding and chosen ground.

Blocked by: nothing.

- [x] Kit `list_row(id)` with `size` (Medium 26, Large 30), `selected`, `appearance` (Default, Sidebar with its edge bar), `disabled`; screen readers hear `selected`. `list_row_on` goes
- [x] Picker rows (`open_picker/*`, `live/picker.rs`, `live/android.rs`), Device and Files rows, the right dock's rows, Settings' nav
- [x] Popup rows (Search history, slash commands, completions, path suggestions) are 26 pt like menus: today four heights
- [x] `menu_row` takes a second line (`description`) and dims itself when disabled: `add_menu` (`devices/dock.rs`), the shell menu of `devices/tab.rs`, `files/rows.rs`

Left: Highlight Rule, Text Highlight and "Hidden by the Scope" rows (hover without a press), the device status bar's own box, the Files footer. `Checkbox::grows` was added for a Browser tab's two lines.
