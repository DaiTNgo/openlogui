# 04: Look-alike buttons, chips and section titles on kit builders

**Type:** AFK. **Status:** needs-triage. **Blocked by:** nsh-base 01 verified (tests green).

Same look, hand-written in screens: `commands/dock::small_btn`, `format_templates_ui::small_btn`, `tab_bar::close_box`, `view_bar::{arrow_btn,regex_btn,field_btn}`,
`bottom/view::place_btn`, `log_format_ui::pick_btn`; chips `commands/dock::chip`, `scope_ui::chip`; section titles `start::section`,
`devices/settings::section`, `format_templates_ui::section`; muted notes `live/picker::note`, `compare/picker::note`, `commands/tab::note`.
Decide per group: one `kit` builder with a variant (size, color) or keep because the look really differs (say why). Buttons go
through nsh-base `Button` as in ticket nsh-base 01 so they gain focus and keys.

- [ ] Each group: merged or kept with a reason in a comment
- [ ] `tests/views/kit_buttons.rs` guard extended to the screens where merged
- [ ] No layout shift
