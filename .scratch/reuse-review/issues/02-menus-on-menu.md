# 02: Hand-drawn menus on `Menu` / `ContextMenu`

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

These draw menus by hand (no arrow keys, no menu role, some no outside-press close):
- devices/files.rs: `row_menu` (:1899), `logcat_menu`, folder menu, built from `menu_box`/`menu_item` (:1641-1670), opened through raw `overlay()` (:1493, :1852). `cols_menu` (:1525): checkable rows in `popover_at`.
- devices/dock.rs:157-182 `dev-menu`: 3 `row_btn` items in `popover_at`.
- picker_ui.rs:610 `pop_menu`: absolute card at a fixed left offset, no anchor; 6 sites (picker_ui:825 ×2, :1400; live/picker.rs:867-870).
- commands/tab.rs:840-856 + :939 `set_options`: absolute box with its own open flag, ends with "+ New Set…".

nsh-base: `ContextMenu` (menu.rs:2590), `Menu` (menu.rs:2246), `MenuItem` with `destructive`, `checked`, `disabled` (menu.rs:3274). Key hints and the bold default item go in item children.

- [ ] Each site above is `Menu` (trigger) or `ContextMenu` (right click); `menu_box`/`menu_item`/`pop_menu` deleted
- [ ] Files: the row is selected before the menu opens (do it in the open-change handler)
- [ ] Same look (kit tokens); Up/Down/Return/Escape work; outside press closes
- Optional: button-opened native dropdowns (log_format_ui:2262, live/ui:186, right_dock:520-547, hl_ui:212, devices/ssh_fill:174) can become `MenuButton` for the button role; behaviour unchanged.
