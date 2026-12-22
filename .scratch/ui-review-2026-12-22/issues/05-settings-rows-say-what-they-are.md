# 05: Settings: the hidden Reset, the page list, the choices

**Type:** AFK. **Status:** needs-triage. **Blocked by:** None; same rows as `ui-behaviors/03`.

- **Reset** (`row.rs` `line`): kept at opacity 0 while the value is the default, so nothing moves. It still has a press, so nsh keeps it as a Tab stop (`tab_neighbor` does not look at opacity) and it is read as "Reset to default". Every unchanged row should have an invisible stop; a switch row has three in all. Hovering the empty place shows its tooltip.
- **Page list** (`page.rs` `nav`): the page shown is only a color; no `selected` for screen readers, and the blue "changed" dot has no words. The Device form's index next door does say `selected`.
- **Choices**: every segmented choice in Settings, the Device form and the picker is named "Choice" (`segments("Choice", ..)` in `row.rs`, `fields.rs`, `parts.rs`), so Sign in, Route, Agent and Light or dark sound the same.
- `↺`, `+` and `−` are text characters; ADR-0046 wants Lucide icons.

- [ ] Reset: disabled, out of the Tab order, no tooltip while there is nothing to reset; its room stays; its label names the setting
- [ ] `selected` on the page shown, and "changed" in the label of a page with a dot
- [ ] `segments` gets the row's own label
- [ ] Icons from Lucide
- [ ] A test: Tab through a page of unchanged rows never lands on `reset-*`
