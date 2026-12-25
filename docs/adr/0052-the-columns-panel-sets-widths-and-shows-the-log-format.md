# 0052. The Columns Panel Sets Widths And Shows The Log Format

_Extends ADR-0021 (one switch per column for both views) and ADR-0027 (column resize)._

## Context

The Columns section only switched columns on and off. Widths were reachable only from the Column Header, a Detected Field's name (`req`, `res`) did not say what it held, and the panel did not say which Log Format the columns came from.

## Decision

- The panel names the Log Format the Log Space reads with, with "Change…" (the status bar's menu).
- Each column shown has a width: "Auto" or the pixels set by hand. It opens Auto-fit, Narrow to header and a number; "Auto-fit all" is in the panel's head. The widths are those of ADR-0027.
- Under a Detected Field's name is the value most lines hold, whether it is on or off.
- No reordering: columns keep the order of the Log Format, then the Detected Fields switched on (ADR-0021). Dragging rows was tried and removed.
- No sorting: lines stay in the Row Order.
- Values show as stored (ADR-0007): no per-column display format.

_Added 2026-12-25:_ The panel's first row is "Line numbers", which is no column: it shows or hides the numbers of the Gutter in both views, for every Log Space (kept in the app's settings file, with no row in Settings). It has no width, and "Show all" leaves it as it is.
