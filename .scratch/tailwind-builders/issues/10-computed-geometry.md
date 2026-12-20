# 10: Computed geometry re-expressed with builder steps

**What to build:** Replace arithmetic on the removed constants (about 60 sites: `FIELD_INSET`, `ROW_H - 8.0`, `BTN_SM - ICON`, `COL_HEADER_H + SM`, `ROW_H + XS`, `NAME_X - SM`, `XL - XS` (= 6, `_1p5`), `MD + SM` (= 14, `_3p5`), `2.0*BTN + XXS + ...`, `SM - XS`) with a builder step, flex centering or padding, or a value read from the sibling's step. List: `view_bar.rs` 30/47/181, `title.rs` 47/50, `live/ui.rs` 43/46, `devices/settings.rs` 1351, `otel_tab.rs` 811/1078/1105/1167/1263, `patterns_tab.rs` 1026/1030/1129/1196/1197, `devices/files.rs` 1165/1635, `left_dock.rs` 334/381, `right_dock.rs` 67/87/196/205/329/608/740, `hl_ui.rs` 273, `live/sources.rs` 559/563, `col_resize.rs` 273, `commands/tab.rs` 938, `ruler_lens.rs` 368.

**Blocked by:** 09

**Status:** ready-for-agent

Rule (owner, 2026-12-20): no hard-coded values; the only literals left are negative offsets with `// token-ok: negative offset`. Use the `nsh-core` builders as they are; do not add constants. Research and counts: tickets 01 to 04. Parallel-agent rule: code and commit only, the owner runs tests.

- [ ] No arithmetic on a design constant remains; each result is a step builder, centering (`items_center`), or the value of a step used by the neighbour
- [ ] Conditionals inside `px()` (`bottom/view.rs` 301, `commands/tab.rs` 367 and 517, `terminal.rs` 1227, `grid.rs` 575 and 582, `status_bar.rs` 83, `kit.rs` 624) become `if`/`when` choosing between two builders
- [ ] Computation that follows the user's data font stays computed (column fit in `grid.rs` 221/297/1425, `patterns_tab.rs` 1054–1080, `status_bar.rs` 197/200, `devices/files.rs` 609, `bookmarks_image.rs` pixel math) and holds no design literal
- [ ] Negative offsets are the only literals: `bottom/view.rs` 33–35, 439, 519, 521, 322; `tab_bar.rs` 412–413; `devices/dock.rs` 254; `devices/files.rs` 1822, each with `// token-ok: negative offset`
