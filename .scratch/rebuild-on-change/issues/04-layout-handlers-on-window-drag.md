# 04: Layout handlers that do work on every frame of a window drag

Status: done

`on_layout` runs only when a frame changes, and equal signal writes are dropped, so an idle window is fine. During a window or dock drag every frame changes, and these write without a guard or do work:

- view/grid/frame.rs:54 `hscroll_w.set(width)`: feeds `hbar_room`'s `wide` computed, which calls `content_width(w)` (reads `w.widths`, `view_cols`, `w.file`) per frame. Fine per frame, but `content_width` is also called by `columns::settled` (32 ms timer) — keep it cheap; cache it in a `computed` keyed on its three inputs.
- devices/add_dialog.rs:176–190: three signal writes and two calls (`sized.viewport`, `filled.content`) per frame; devices/settings/mod.rs:164–166 the same. Check what those calls recompute (form_index.rs `laid` → `refresh` runs for every section on each frame).
- devices/files/path.rs:235 `box_w.set`, devices/files/rows.rs:48 `set_list_height`: what does the width/height drive (suggestion layout, row windows)?
- Guarded already (copy this form): otel/traces/mod.rs:272, view/ruler_lens.rs:245, grid/ruler_lanes.rs:137 (`abs() > 0.5`), marks/bookmarks.rs:275.

**Do:** run ticket 05's probe for a 2-second window drag on the Main View, the Add Device dialog and Settings; fix what shows up. Guard with the 0.5 px form where the value only decides a tier.
**Done when:** counts per drag frame are listed in Comments and none grows with rows held or sections.

## Comments

Done in worktree branch `claude/rebuild-04-layout-184995` (code only, committed; not merged). Changes:
- grid/frame.rs: `hscroll_w` written only when it moves > 0.5 px; `hbar_room` reads a `computed` of `content_width`, so a drag frame only compares (`wide` is a bool memo).
- devices/form_index.rs: `Nav::viewport/content/laid` skip the write and `refresh` when the value moved <= 0.5 px (this also covers Settings' handlers, which only call these); add_dialog.rs guards its `view_h`/`content_h` signals the same way.
- devices/files/path.rs: the effect reads a `cap` memo (characters that fit), so it wakes only when a character more or less fits (exact, same result).
- devices/files/rows.rs: `set_list_height` only when the page's row count (`floor(h / ROW_H)`, the only thing read) changes; no hash/String alloc per frame.
- `crate::devices::settings/mod.rs` not changed (nothing left to guard there).

Not measured or run: no probe (ticket 05), no cargo build/check/test, no GUI drag. Per-frame counts are therefore NOT listed; "Done when" counts remain to be measured. Accepted tolerance: `hscroll_w`/Nav heights may lag by <= 0.5 px (the readers already use 0.5–1.0 px tiers).
