# 18: Dropdown triggers and menu rows

**Type:** AFK. **Status:** ready-for-human (done 2026-12-22 on `claude/kit-components`). **Blocked by:** 10. From the review of 2026-12-22 (source read, not run).

**Triggers** (a box with a value and ▾) are drawn at least 7 times: `settings/font_picker.rs` and `settings/appearance.rs` `control` (both 220 wide), `devices/settings/route.rs` (`set-route-menu`), `formats/editor/telemetry.rs` `pick_btn`, `highlight/panel.rs` `picker_button`, `commands/tab.rs` (`cmd-set`), `devices/tab.rs` `button_face`. Some use the character `▾`, some Lucide `ChevronDown` in 3 sizes. Only the ones inside `Select` or `Menu` say that they open something.

**Menu rows** on nsh-base `menu_item()`: `files/picker/parts.rs` `opt_row`, `commands/tab.rs` `option`, `devices/dock.rs`: same hover, focus and tick, three paddings.

**Suggestions**: `devices/ssh_fill.rs` draws its rows by hand again (`ui-review-2026-12-22/06`).

- [x] `kit`: `select_trigger(value, width)` (error edge, disabled, `has_popup` / `expanded`; usable as the trigger of `Select` and `Menu`) and `menu_row(label, hint, tick, disabled)`
- [x] The places above use them; one chevron, one size
- [x] This also does the trigger part of `ui-behaviors/05`: check it there
- [x] Test ids unchanged; the related tests pass. The look stays, except where a box above picks one of several

## Result, 2026-12-22

The Columns trigger of Device Files stays by hand (an icon with a chevron).
