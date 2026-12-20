# 02: Hand-drawn menus on `Menu` / `ContextMenu`

**Type:** AFK. **Status:** resolved (on branch, not built or tested). **Blocked by:** None.

These draw menus by hand (no arrow keys, no menu role, some no outside-press close):
- devices/files.rs: `row_menu` (:1899), `logcat_menu`, folder menu, built from `menu_box`/`menu_item` (:1641-1670), opened through raw `overlay()` (:1493, :1852). `cols_menu` (:1525): checkable rows in `popover_at`.
- devices/dock.rs:157-182 `dev-menu`: 3 `row_btn` items in `popover_at`.
- picker_ui.rs:610 `pop_menu`: absolute card at a fixed left offset, no anchor; 6 sites (picker_ui:825 ×2, :1400; live/picker.rs:867-870).
- commands/tab.rs:840-856 + :939 `set_options`: absolute box with its own open flag, ends with "+ New Set…".

nsh-base: `ContextMenu` (menu.rs:2590), `Menu` (menu.rs:2246), `MenuItem` with `destructive`, `checked`, `disabled` (menu.rs:3274). Key hints and the bold default item go in item children.

- [x] Each site above is `Menu` (trigger) or `ContextMenu` (right click); `menu_box`/`menu_item`/`pop_menu` deleted
- [x] Files: the row is selected before the menu opens (do it in the open-change handler)
- [ ] Same look (kit tokens); Up/Down/Return/Escape work; outside press closes
- Optional: button-opened native dropdowns (log_format_ui:2262, live/ui:186, right_dock:520-547, hl_ui:212, devices/ssh_fill:174) can become `MenuButton` for the button role; behaviour unchanged.

## Comments

2026-12-21, branch `claude/reuse-02-menus-e895d0`, written without building or testing (no cargo run allowed in this session).

Done:
- `overlay_kit.rs`: `menu_popup_style`, `menu_list`, `menu_sep`, `menu_row` (label, key hint, danger, bold), `menu_check_row` (the Columns ticks, drawn here, menu stays open).
- Files (`devices/files.rs`): Columns = `Menu` on the Columns button; row menu, folder menu and Logcat menu = `ContextMenu` (`ctx_menu`, `ctx_menu_fill`) around the row / the list. `rt.menu` / `rt.dir_menu` stay the app's open state (controlled), `row_context` runs in the open-change handler, so the row is selected first. `menu_box`, `menu_item`, `menu_sep` and the raw `overlay()` menus are gone.
- Devices dock (`devices/dock.rs`, `left_dock.rs`): the ▾ is the trigger of a `Menu`; `add_menu(w, anchor, trigger)`. Quick Connect stays a `popover_at` card.
- Picker (`picker_ui.rs`, `live/picker.rs`): `tok(..)` is now the `Menu` trigger and takes its items; `pop_menu` and the `menus` argument of `foot` are deleted; `pk.opt.pop` is still the open state (Esc etc. clear it).
- Commands tab (`commands/tab.rs`): `set_options` is `set_menu`, a `Menu` on the Set button; `Draft::set_open` is the open state.
- The optional `MenuButton` conversions were not done.

Gaps in nsh (asked of nsh, not rebuilt):
- `Menu` hangs from its trigger and `ContextMenu` opens at the pointer; neither takes an anchor point or an anchor element. So a row's ⋯ cannot open the menu under the ⋯ (Align::End) any more: the ⋯ sets the open state and the menu opens as from the keyboard, below the row (the row is the trigger). A right click still opens at the pointer. This is a small look change to check in screenshots; if it matters, ask nsh for `anchor`/`anchor_point` on `ContextMenu`.
- `rt.menu_at` is now written by nobody but kept (field in `Rt`); `dir_context(.., at)` gets a zero point, `dir_menu` only means "open". Remove both when tests are green.

Left open (needs build, tests or screenshots):
- [ ] It compiles: builder names were taken from nsh-base's tests (`menu().open(|| Some(..)).on_open_change(|e: &MenuEvent| ..).trigger(..).popup_style(|s| ..)`, `menu_item().on_select(..).checked(..).destructive(..)`). Unchecked: `border_color(move || ..)` / `opacity(move || ..)` in `menu_check_row`, `.opacity()` / `.flex_1()` on `MenuItemElement` / `ContextMenuElement`, `.hover(..)` / `.focus(..)` on `MenuItemElement`.
- [ ] Looks: popup card (width, border, background), item height, hover/focus ground, the Columns tick, the dock ▾ keeps its height (`h_full`), the list `ContextMenu` still fills the pane (`ctx_menu_fill`), the Set menu rows.
- [ ] Up/Down/Return/Escape and outside press in each menu; a right click on a row opens the row's menu, not the folder's (nested `ContextMenu`s); the Logcat row and file rows still scroll to the cursor.
- [ ] Tests that press `dev-more-*`, `dev-m-*`, `dev-dm-*`, `dev-col-*`, `pk-*-menu`, `cmd-set-*`, `dev-menu-*` (tests/devices_files, tests/live) still find the items; the menu popup is a separate overlay now.
- [ ] Speed of a folder with thousands of rows: each row now has a `ContextMenu` component (items are made only when it opens).
