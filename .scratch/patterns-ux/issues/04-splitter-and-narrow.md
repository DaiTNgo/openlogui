# 04: Splitter, and below the list when narrow

**What to build:** the user sets how wide the details are, and Patterns stays usable in a narrow column of the Bottom View.

**Blocked by:** 03.

**Status:** ready-for-agent

- [ ] At 660 pt and wider the details are beside the list, under it below that. The layout follows the group's own width, not the window's
- [ ] The splitter works as those of the OpenTelemetry tab do: a guide line while dragging, the width applied on release, Esc leaves it
- [ ] The list keeps at least 360 pt, the details at least 300 pt
- [ ] The width is kept for the whole app, in a config file; a double click puts the default back
- [ ] A kept width that does not fit is narrowed for display and not overwritten
- [ ] Below the list, the details take at most 58% of the height and at least 3 rows of the list stay in sight
- [ ] Going over the limit keeps the pattern, the marked wildcard and the values: nothing is read again
- [ ] The group's least width stays 360 (`bottom/layout.rs`)
- [ ] Headless tests at 360, 659, 660 and 1200 pt

## Comments

2026-12-24. Model: `otel/traces/widths.rs` with `kit::Drag`, `kit::strip` and `guide_line`. What both need goes into `kit`, not a copy.
