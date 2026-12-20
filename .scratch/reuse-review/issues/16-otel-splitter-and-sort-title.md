# 16: Otel Tab splitter, old Bottom View splitter, `sort_title` ×2

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

- otel_tab.rs:739-842 (`split_touch`, `splitter`, `guide` with the "N px" label) re-implements the guide-line resize of col_resize.rs:190-300. Make col_resize generic over the target (decided UX: guide line, width on release), or use `nsh_base::resize_handle` where a live resize is fine.
- bottom/dnd.rs:576 old `splitter` still sits next to `handle_splitter`: check callers, delete if none.
- `sort_title` patterns_tab.rs:1071 and otel_tab.rs:1045 are near-identical (width `f32` vs `Option<f32>`), same for the titles row (patterns 1093, otel 1063): one kit builder.

- [ ] One resize-with-guide implementation; one `sort_title`
