# 11: Local constants snapped to steps, area: docks, tabs, shell chrome

**What to build:** Local `const X: f32 = <number>` and `px(<literal>)` in `title.rs`, `tab_bar.rs`, `left_dock.rs`, `right_dock.rs`, `status_bar.rs`, `view_bar.rs`, `view_nav.rs`, `history.rs`, `inspector.rs`, `bottom/*`, `grid.rs`, `col_resize.rs`, `ruler_lens.rs`, `layers.rs`, `live/*` become step builders (card or column widths included). Off-scale values (400/420/520/560/680, 9/13/18, 17/18/22) snap to the nearest step.

**Blocked by:** 09, 10

**Status:** ready-for-agent

Rule (owner, 2026-12-20): no hard-coded values; the only literals left are negative offsets with `// token-ok: negative offset`. Use the `nsh-core` builders as they are; do not add constants. Research and counts: tickets 01 to 04. Parallel-agent rule: code and commit only, the owner runs tests.

- [ ] No `const X: f32 = <number>` for a length and no `px(<literal>)` in these files except negative offsets; every `token-ok` that is not a negative offset is gone
- [ ] The literals `px(0.0)` become `_0` steps (`min_w_0`, `top_0`…); `px(1.0)` becomes `border_1` or a step
- [ ] `ruler_lens.rs` fractional geometry (`relative(frac)`) is not a length literal and stays
- [ ] Screen check of each surface; pick the adjacent step where one looks wrong
