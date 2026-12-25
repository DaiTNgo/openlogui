# 04: Highlights, Text Highlights, Highlight Templates

**Type:** AFK. **Status:** done on a branch, not tested (2026-12-25). **Blocked by:** None.

- [x] Selection-based commands need a selection no Command makes: give `marker.add`, `highlight.add_everywhere`, `highlight.color` args `{row, text}` or `{row, start, end}` so an agent can use them (today only `marker.paint` works).
- [x] Text Highlight (Everywhere): `highlight.text_on {text, on}`, `highlight.text_remove {text}` (right_dock.rs:1056/:1061, marks.rs:1026).
- [x] Rules: `pinned` in `highlight.edit_rule` (right_dock.rs:1300 `pin_rule`), `highlight.move_rule {id, index}` (:1278).
- [x] Templates (hl_ui.rs, format_templates_ui.rs): `highlight_template.pick {id}`, `.only_here`, `.save_as {name}`, `.save_to`, `.back_to`, `.take`, `.dismiss`, `.take_rule {rule}`, `.rename`, `.set_default`, `.delete` (hl_ui.rs:198–:368, format_templates_ui.rs:269–:276).
- [x] Copy rules / Paste / Paste and replace all (hl_ui.rs:609–:625): check `view_settings.*` + `apply_view_settings` already give the same result; if so, note it in 16's allow-list.

## Comments

**2026-12-25:** every box was already in the code (`marks/cmds.rs`, `view/cmds.rs`, `view/hl_templates.rs`); checked by reading. Added: a test, `tests/terminal_commands/agent_reads_view.rs`.

- Copy, Paste, Paste and replace all: `get_view_settings` and `apply_view_settings` with `parts` highlights and `mode` add or replace join the rules the same way (`view_settings.rs` follows `merge_pasted`). Noted in `tests/menu_items.txt`, the allow-list of 16.
