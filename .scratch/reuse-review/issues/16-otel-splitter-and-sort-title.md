# 16: Otel Tab splitter, old Bottom View splitter, `sort_title` ×2

**Type:** AFK. **Status:** resolved (on branch, not built or tested). **Blocked by:** None.

- otel_tab.rs:739-842 (`split_touch`, `splitter`, `guide` with the "N px" label) re-implements the guide-line resize of col_resize.rs:190-300. Make col_resize generic over the target (decided UX: guide line, width on release), or use `nsh_base::resize_handle` where a live resize is fine.
- bottom/dnd.rs:576 old `splitter` still sits next to `handle_splitter`: check callers, delete if none.
- `sort_title` patterns_tab.rs:1071 and otel_tab.rs:1045 are near-identical (width `f32` vs `Option<f32>`), same for the titles row (patterns 1093, otel 1063): one kit builder.

- [x] One resize-with-guide implementation; one `sort_title`

## Comments

- Done (not built): `col_resize::strip` (handle strip + hover line) and `col_resize::guide_line` (guide + "N px" label) are now shared by the Column Header and the Otel Tab splitters; the touch state machines stay per target (their positions and ranges differ). `kit::sort_title` (generic over the sort signal) and `kit::titles_row` replace both copies.
- `bottom/dnd.rs::splitter` is NOT unused: `bottom/view.rs:636` (column splitters, double-press = equal widths, ADR-0047 exception) calls it. Left in place.
- [ ] Left open: build + tests; screenshot of an Otel splitter drag (guide line and label unchanged) and the sort titles in Patterns and Otel tabs.
- 2026-12-23: the touch state machines are one too now: `kit::Drag` (`kit/resize.rs`, ADR-0047 amendment 2026-12-23), for the Column Header, the Otel splitters, the docks, the Bottom View and the Log Terminal.
