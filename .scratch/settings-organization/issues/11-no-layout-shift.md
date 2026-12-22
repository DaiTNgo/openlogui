# 11: Nothing moves in Settings when a value or a state changes

**What to build:** The seven rules of the accepted design (canvas "Settings: global, five pages, no layout shift", artboard "Layout shift rules").

**Blocked by:** 10, 02, 03, 06 (final rows and pages)

**Status:** ready-for-human

`ui-tokens-layout-shift/22` already fixed the number-error line and the Keymap note line; do not redo them.

- [ ] Every setting row has one fixed height; help is cut at two lines; nothing adds a line inside a row
- [ ] Changed dot, ↺, unit and the status button keep their space (opacity/visibility, never removed)
- [ ] Dependent rows (Port, Allow control, Allow devices) dim, never vanish
- [ ] The MCP Server block has one height for Off, Running and Failed (a long reason is cut to one line, whole text in the tooltip); the Allow devices count line is one line
- [ ] Nav width, control column width and number field width do not depend on the value
- [ ] The page title block has a fixed height and the scroll gutter is reserved, so changing page or searching does not move the title
- [ ] The selected page changes color, not font weight (already so)
- [ ] A harness test where bounds can be measured: MCP off → on moves no row; changing a value moves no row

## Comments

2026-12-22: implemented on branch `claude/settings-organization`; not compiled, not tested, not merged into main.
