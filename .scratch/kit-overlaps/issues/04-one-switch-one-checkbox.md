# 04: One Switch, one Checkbox

**Type:** AFK. **Status:** done 2026-12-22. From the review of 2026-12-22, rewritten the same day: one component with props (`../README.md`).

Two components, not one with Button: nsh-base gives each its own role and state, and the text beside it is pressed too.

The API: `../api.md`, "Switch" and "Checkbox".

- [x] `checked` is reactive, so the row stays while its value changes; that is all that sets `tick_row_live` apart from `tick_row`
- [x] Without `label` the control stands alone (`switch_btn` today); with it, the row takes the pointer and the control the keyboard: one Tab stop
- [x] `label_position(Before)`: the switch after its text (`settings/row.rs`, `shell/right_dock.rs`)
- [x] A row that is only shown (always ticked, or matched by a glob: `live/picker.rs`, `live/open_picker/local.rs`) keeps the paint-only `tick_box`: `disabled` would dim what is in use
- [x] Gone: `switch_row`, `switch_btn`, `switch_in_row`, `tick_row`, `tick_row_live`, `tick_in_row`, `checkbox_in_row`, `checkbox_btn`; the paint-only `checkbox` is `tick_box`. `press_of` / `run_of` are private to `kit/`
- [x] The row-by-hand callers `live/android.rs` and `live/sources.rs` use `checkbox` with `label`
- [x] `tests/views/kit_buttons.rs` and `no_own_looks.rs` (one Tab stop) check the new names
