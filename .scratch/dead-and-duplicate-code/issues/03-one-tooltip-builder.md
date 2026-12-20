# 03: One tooltip builder

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

`start::{tip, tip_live, tip_bubble}` are the builders over `nsh_base::Tooltip` (ticket nsh-base 02). `view_bar::tip_box` and
`log_format_ui::tip` are copies. Replace their calls with `start::tip`/`tip_live` and delete them. Move `tip*` to `kit.rs` or
`overlay_kit.rs` so screens do not import from `start.rs`.

- [ ] One definition each of tip, tip_live, tip_bubble
- [ ] Looks identical (same dark bubble)
