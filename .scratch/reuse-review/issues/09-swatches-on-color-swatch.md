# 09: Rule color swatches on `ColorSwatch`

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

right_dock.rs:1074-1085 (`new_rule`) and :1351-1362 (`recolor_row`) are the same swatch row, no label or focus. `ColorSwatch` (color_picker/mod.rs:1016) works alone and reports press; `selected_style` only works inside a `ColorPicker`, so keep our selected border.

- [ ] One kit swatch row on `ColorSwatch`, both sites use it; each swatch has the color's name as label
