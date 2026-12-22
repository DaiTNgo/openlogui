# 10: Field and select take a size

**Type:** AFK. **Status:** done 2026-12-22. From the review of 2026-12-22 (`../reviews/`).

Fluent `size` of Input and Dropdown.

Blocked by: 08.

- [x] `field(..)`, `field_box_on`, `select_trigger`, `dropdown` take `size`: Small (22), Medium (26, today's `field_sm`), Large (30). Write in `api.md` which place uses which, matching ticket 09
- [x] No `.h(..)`, `.font_family(..)`, `.text_sm()`, `.border_color(..)` on a field in a screen: `mono`, `invalid`, `disabled` are props
- [x] `text_area` and `spin_button` in the kit: `cmd-script`, `stepper_number`; `cmd-name` and `format-template` on `field` Large
- [x] The same field has one width: `OPT_FIELD_SM_W` 150 is `NAME_SM_W`; `NAME_W` (form.rs), `TEL_INPUT_W`, `ARGS_W` are `size::NAME_W`
- [x] `format-preview-pick` and `cmd-set` use `dropdown` / `select_trigger`

Left: the off boxes `pk-space-name-off` and `pk-opt-name-off` (the kit has no disabled field), and the "value set" edge of From/To (`style-ok`). `format-preview-pick` keeps the native menu behind a `select_trigger`. `FieldLook::width` was added for fields that follow what is typed.
