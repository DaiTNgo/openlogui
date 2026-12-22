# 13: Icon buttons: one builder

**Type:** AFK. **Status:** ready-for-human (done 2026-12-22 on `claude/kit-components`). **Blocked by:** 10. From the review of 2026-12-22 (source read, not run).

The kit has `icon_btn`, `small_icon_btn`, `box_btn`. Features still make their own:

| Where | What the kit lacks for it |
|---|---|
| `devices/files/mod.rs` `tool`, `tool_label` | disabled (now only opacity and an `if` in the press: still a Tab stop, not read as dimmed); icon with a word |
| `shell/bottom_view.rs` `btn`, `place_btn` | a press that gives the pointer position, to place a menu |
| `view/bar.rs` `field_btn`, `arrow_btn`, `regex_btn` | a button inside a field; a toggle whose mark is mono text |
| `devices/settings/meta.rs` `chip_x` | the small × in a chip: bare `view()`, no focus style |
| `commands/dock.rs` `small_btn` | nothing: the tooltip `small_icon_btn` should have by itself |
| `highlight/format_templates.rs` `small_btn` | nothing: a new name for `text_btn_in`, delete it |

- [x] The kit builder covers: size, on/off, disabled, tooltip from the label, press with the position, icon + word
- [x] The seven places call it; their local functions are gone
- [x] `↺`, `+`, `−`, `▾`, `←`-like text marks used as icons become Lucide (ADR-0046)
- [x] Test ids unchanged; the related tests pass. The look stays, except where a box above picks one of several

## Result, 2026-12-22

By hand still: the Columns trigger (`devices/files/menus.rs`), the stepper faces inside `NumberInput`, `cmd-set`. The ↑ ↓ of `view/bar.rs` stay text: they name keys. The ⚠ marks stay text: CONTEXT.md lists no icon for them.
