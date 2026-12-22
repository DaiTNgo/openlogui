# 04: Layout handlers that do work on every frame of a window drag

Status: needs-triage

`on_layout` runs only when a frame changes, and equal signal writes are dropped, so an idle window is fine. During a window or dock drag every frame changes, and these write without a guard or do work:

- view/grid/frame.rs:54 `hscroll_w.set(width)`: feeds `hbar_room`'s `wide` computed, which calls `content_width(w)` (reads `w.widths`, `view_cols`, `w.file`) per frame. Fine per frame, but `content_width` is also called by `columns::settled` (32 ms timer) — keep it cheap; cache it in a `computed` keyed on its three inputs.
- devices/add_dialog.rs:176–190: three signal writes and two calls (`sized.viewport`, `filled.content`) per frame; devices/settings/mod.rs:164–166 the same. Check what those calls recompute (form_index.rs `laid` → `refresh` runs for every section on each frame).
- devices/files/path.rs:235 `box_w.set`, devices/files/rows.rs:48 `set_list_height`: what does the width/height drive (suggestion layout, row windows)?
- Guarded already (copy this form): otel/traces/mod.rs:272, view/ruler_lens.rs:245, grid/ruler_lanes.rs:137 (`abs() > 0.5`), marks/bookmarks.rs:275.

**Do:** run ticket 05's probe for a 2-second window drag on the Main View, the Add Device dialog and Settings; fix what shows up. Guard with the 0.5 px form where the value only decides a tier.
**Done when:** counts per drag frame are listed in Comments and none grows with rows held or sections.
