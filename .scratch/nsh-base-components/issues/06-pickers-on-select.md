# 06: Pickers on `Select`

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None. From 03 (row 3).

Start with the Jump Server list in `devices/settings.rs` (overlay + anchor + filter input + `on_press_outside`): make it `nsh_base::Select` with `searchable`, our trigger and row look. Then find the other dropdowns that choose one value (`grep "overlay()"`; menus are ticket 02).

- [ ] Open with Down/Space/Return, typeahead, Esc and outside press close, focus returns to the trigger
- [ ] Same look; the popup is right on WARP (no GPU)
- [ ] The Jump Server filter keeps its placeholder and label
