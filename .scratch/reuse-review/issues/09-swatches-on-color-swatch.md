# 09: Rule color swatches on `ColorSwatch`

**Type:** AFK. **Status:** resolved (on branch, not built or tested). **Blocked by:** None.

right_dock.rs:1074-1085 (`new_rule`) and :1351-1362 (`recolor_row`) are the same swatch row, no label or focus. `ColorSwatch` (color_picker/mod.rs:1016) works alone and reports press; `selected_style` only works inside a `ColorPicker`, so keep our selected border.

- [x] One kit swatch row on `ColorSwatch`, both sites use it; each swatch has the color's name as label

## Comments

- Done: `kit::swatch_row` (crates/log_nsh/src/kit.rs) builds each swatch on nsh-base `color_swatch()` with `RULE_COLOR_NAMES` as label; `new_rule` and `recolor_row` in right_dock.rs call it. Our selected border (`fg_2` vs `background`) is kept on the host view; test ids unchanged (`hl-color-{i}`, `hl-recolor-{id}-{i}`).
- Not built or tested: check it compiles (`.color(Some(rgb(c).into()))`, `.border_color(closure)` on the component builder), that the 2px border still looks the same (ColorSwatch clips its fill with `overflow_hidden`), that the focus ring shows, and the hl-color/hl-recolor tests.
