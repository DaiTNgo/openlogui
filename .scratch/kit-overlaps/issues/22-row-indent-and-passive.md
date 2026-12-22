# 22: Rows: an indent, and hover without a press

**Type:** AFK. **Status:** done 2026-12-22. From the look at what tickets 11 and 12 left, 2026-12-22.

Blocked by: nothing.

- [x] `indent(f32)` on `list_row`, `checkbox` and `switch` rows, for names that line up with the names above (Fluent `Tree` indents its items by level). Six `style-ok` lines go: four in `shell/right_dock.rs`, two in `filter/panel.rs`
- [x] `ListRow::passive()`: hover, no pointer and no press, for a row whose controls are pressed (Fluent `ListItem` without `onAction`). Highlight Rule (`highlight/panel.rs`), Text Highlight (`marks/markers.rs`)
- [x] Already possible with today's props: "Hidden by the Scope" rows (`focus/patterns.rs`, `inert`), `compare-fold-*`, `format-start-*` and `token-*` (`grows`)

## As built

`passive` rows that are dimmed use the lighter fade (0.60) of a rule switched off. A rule whose column is not in this Log Space has the same fade now (was 0.45).
