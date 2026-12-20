# 07: Dock and Bottom View edges on `ResizeHandle`

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None. From 03 (row 4).

Use `nsh_base::ResizeHandle` (states idle/hover/pressed/dragged, size range) for the docks' inner edges and the Bottom View's top and column edges (`bottom/dnd.rs` splitters). Keep `col_resize.rs` (guide line, width on release) and the Bottom View's drop logic (ADR-0034).

- [ ] Same hit width, same cursor, double click on a splitter still fits (`fit_split`)
- [ ] Sizes persist as today; limits (`split_max`) unchanged
- [ ] No layout shift on hover (bottom-no-shift)
