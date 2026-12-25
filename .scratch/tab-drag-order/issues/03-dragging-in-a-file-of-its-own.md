# 03: Dragging in a file of its own, copies removed

Status: needs-triage
Type: task
Blocked by: 01, 02

No change of behavior.

- **One job per file:** `shell/tab_bar.rs` went from 586 to 695 lines (R15 splits at about 600) and both draws tabs and runs the drag. Move `Held`, `Hand`, `TabDrag`, `draggable`, `drop_place` and `after_half` to `shell/tab_drag.rs`.
- **Same lookup twice:** `position(|t| t.is_user() && key_of(t) == s)` in `keys.rs` and `tab_bar.rs`. One function in `tab_order.rs`.
- **Same box twice:** `page_tab` and `log_tab` repeat the tab's box and its name. One `tab_box(on, key, reveal)`. The copy is older than the drag.
- **A pair that travels:** `(StripTab, bool)` in `Held`, `drop_place`, `moves`, `move_tab`. A small `DropAt { to, after }` names it.
- **The line:** `draggable` nests two `when`s in a third to draw one line. One `when` with `drop_edge(after)` inside a `dynamic`, or `DropAt` read once, says the same.

- [ ] `tab_drag_order`, `tab_strip_reveal`, `tab_signs`, `shortcuts`, `agent_groups` and `no_own_looks` as before
- [ ] `scripts/check_layout.sh`
