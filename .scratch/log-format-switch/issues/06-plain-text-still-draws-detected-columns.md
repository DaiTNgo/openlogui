# 06: Plain text still draws the Detected columns switched on before

**Type:** bug

**Status:** needs-triage

**Blocked by:** None

## Problem

User report (2026-12-25, screenshot): a Live Log Space of JSON lines reads with "Plain text", yet `responseTime detected` and `res detected` still have a Column Header and an empty cell in every row, which push MESSAGE to the right edge. Found by reading the code, not reproduced in a test.

- Detected Fields switched on are kept by key in `det_cols`, apart from the Log Format. Nothing looks at them again when the format changes: the effect in `src/lib.rs` ("The Log Format of the shown Log Space changed") only calls `keep_cols_only`, which is about `Cols::off`.
- `Cols::layout` (`log_core/src/view_cols.rs`) adds every key of `det_cols` the format does not name itself. For Plain text `fields` is empty, so it adds them all.
- Plain text reads no field (`parse_with_format`: the whole line is MESSAGE), so those cells are always empty.
- They cannot be switched off in Columns: its Detected group lists only fields the lines hold now (`detected_keys`), and there are none. Only a right click on the header, "Hide column", takes one away.
- They can stay wide: `WidthMemo::seen` keeps the widest an Auto column has been, for as long as the Log Space keeps its key.

The same happens, less visibly, with any Log Format that matches the lines (Logcat, Nginx, the user's own): a Detected Field switched on under Auto-detect stays as an empty column with no switch.

`CONTEXT.md` (Auto-detect) says of `raw`: "each line shows as received, in MESSAGE alone".

## What to build

1. `Cols::layout` adds no Detected Field when the format names no field (Plain text), as `Cols::listed` already does for TIMESTAMP. Both views, the Column Headers, the widths and the MCP `columns` go through it. `det_cols` itself is not changed, so going back to Auto-detect shows them again.
2. With any other format, Columns also lists a Detected Field that is switched on but that no line holds, so it can always be switched off there. It is not hidden on its own: in Live the fields may come with a later line, and a column that comes and goes moves the layout.

- [x] Test (`view/cols.rs`): the layout of `builtin-raw` with `det` = `region` is empty; SOURCE alone in a Log Space of several files
- [x] Test (`tests/views/columns.rs`): `region` on, pick Plain text: no `region` header in either view; back to Auto-detect: it shows again
- [x] Test (`tests/views/columns_panel.rs`): `region` on, pick a format that matches the lines without it: `col-det-region` is listed and switches it off

## Left out

`keep_only` forgets which of the format's columns were off when the format has none of them, so trying Plain text and going back shows a hidden LEVEL again. ADR-0022 decided this.

## Done (2026-12-25, branch `claude/epic-lederberg-f75d45`, not merged)

Both parts, with the three tests. A field switched on that no line holds is listed last in Detected and says "no values"; switched off, its row goes. Tested with files, not with a Live Log Space, and not looked at in the app.
