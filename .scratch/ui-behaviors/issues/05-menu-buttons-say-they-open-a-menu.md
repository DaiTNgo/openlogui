# 05: Buttons that open a menu say so

**Type:** AFK. **Status:** needs-triage. **Blocked by:** None. Review of 2026-12-22.

The kit has `icon_btn_popup`, `bar_btn_popup`, `text_btn_popup` (`has_popup`, `expanded`), but nothing calls them
(`#[allow(dead_code)]`), and `has_popup` is not used outside `kit/`. Buttons that open an OS menu (`popup_menu`: Load more ▾,
`pick_btn` in `formats/editor/telemetry.rs`, the row and tab menus' ⋯) or a `popover_at` (Sources, Add Device, History) are read as plain buttons.

- [ ] List the triggers (right-click menus are not triggers), move them to the `*_popup` builders
- [ ] A `popover_at` trigger says expanded or collapsed and looks open while its card shows
- [ ] For an OS menu only `has_popup`: we are not told when it closes, unless `popup_menu` says so (check)
