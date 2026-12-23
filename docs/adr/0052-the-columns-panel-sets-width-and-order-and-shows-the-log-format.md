# 0052. The Columns Panel Sets Width And Order And Shows The Log Format

_Extends ADR-0021 (one switch per column for both views) and ADR-0027 (column resize)._

## Context

The Columns section only switched columns on and off. Widths were reachable only from the Column Header, the order could not be changed, a Detected Field's name (`req`, `res`) did not say what it held, and the panel did not say which Log Format the columns came from.

## Decision

- The panel names the Log Format the Log Space reads with, with "Change…" (the status bar's menu).
- Each column shown has a width: "Auto" or the pixels set by hand. It opens Auto-fit, Narrow to header and a number; "Auto-fit all" is in the panel's head. The widths are those of ADR-0027.
- Under a Detected Field's name is the value most lines hold, whether it is on or off.
- A row is dragged to reorder, within its part: the Log Format's columns (with SOURCE), or the Detected Fields. TIMESTAMP and MESSAGE do not move. The order is one for both views, kept with the Log Space, and undone with ⌘Z. Command: `columns.move`.
- No sorting: lines stay in the Row Order.
- Values show as stored (ADR-0007): no per-column display format.

## Consequences

- The Log Format's order is only the starting order.
- A Detected Field cannot be placed among the Log Format's columns.
- The order is not part of the shared view settings text (ADR-0043).
