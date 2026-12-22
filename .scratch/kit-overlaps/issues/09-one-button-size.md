# 09: One button size per place

**Type:** AFK. **Status:** done 2026-12-22. From the review of 2026-12-22 (`../reviews/`).

A screen should not pick a size each time: 138 calls of `btn` do.

Blocked by: 08.

Rule: `Row` (26) in a dialog, form, card or row, and it becomes the default of `btn`; `Bar` (28) beside a 28 pt field or in a page's head; `Medium` (24) in toolbars; `Small` (22) in panel heads and filters; `Xs` in dense rows.

- [x] `btn` defaults to `Row`; drop the `.size(BtnSize::Row)` calls. Toolbars that relied on the default say `Medium`
- [x] Follow the rule: Compare's dialog and toolbar, the Log Format editor's bars, plugin cards, `mcp-copy-config`, `ssh_fill.rs`
- [x] Cancel / Not now / Edit… are Neutral everywhere (`plugins_page.rs`, `formats_page.rs`, `highlight/panel.rs`)
- [x] Presets like `more_btn`: `remove_btn` (× of a row, 8 places), `dock_btn` (status bar and docks). `ibtn(Ellipsis)` becomes `more_btn` (4 places)
- [x] `Btn` paints its ground while its menu is open (`popup`), and has `icon_position(Before | After)`
- [x] The × of a Bottom View tab is `close_box` of the tab bar
- [ ] The Terminal and Sources buttons of the View Bar are one Button (ticket 18)

Left: the Terminal and Sources buttons of the View Bar stay hand-made: `Btn` needs a slot after the label and a warning state for them. The error and warning counts too.
