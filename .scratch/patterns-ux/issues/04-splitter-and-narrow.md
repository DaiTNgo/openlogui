# 04: Splitter, and below the list when narrow

**What to build:** the user sets how wide the details are, and Patterns stays usable in a narrow column of the Bottom View.

**Blocked by:** 03.

**Status:** ready-for-human

- [x] At 660 pt and wider the details are beside the list, under it below that. The layout follows the group's own width, not the window's
- [x] The splitter works as those of the OpenTelemetry tab do: a guide line while dragging, the width applied on release, Esc leaves it
- [x] The list keeps at least 360 pt, the details at least 300 pt
- [x] The width is kept for the whole app, in a config file; a double click puts the default back
- [x] A kept width that does not fit is narrowed for display and not overwritten
- [x] Below the list, the details take at most 58% of the height and at least 3 rows of the list stay in sight
- [x] Going over the limit keeps the pattern, the marked wildcard and the values: nothing is read again
- [x] The group's least width stays 360 (`bottom/layout.rs`)
- [ ] Headless tests at 360, 659, 660 and 1200 pt

## Comments

2026-12-24. Model: `otel/traces/widths.rs` with `kit::Drag`, `kit::strip` and `guide_line`. What both need goes into `kit`, not a copy.

2026-12-25. Implemented on `claude/patterns-ux-04`; nothing compiled or run. `tests/views/patterns_narrow.rs` and the unit tests of `focus/patterns/layout.rs` are written; the last box waits for a run, and the other ticks mean "written", to be confirmed by it. The shared splitter is `kit::split_drag` / `split_strip`; the OpenTelemetry tab uses it too.

2026-12-25. Merged into `claude/patterns-ux`; the related tests pass there (log_nsh lib and views, log_core pattern). Looked at in the app: the details beside the list, a log with and one without times and levels, light theme only. Boxes still open were not checked.
