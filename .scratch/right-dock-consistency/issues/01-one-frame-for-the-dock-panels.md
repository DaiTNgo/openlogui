# 01: One frame for the panels of the right dock

**What to build:** Scope, Filter, Columns and Highlights stand in the same frame, so switching between them moves nothing the user did not change. Today the Scope's text field touches the line under the head while the other panels leave room; the field, the cards and the row under it start at slightly different places; the Time row of the Filter is set in deeper than what is under it and ends before it; and the hover ground of "Saved Scopes" and "+ Filter by column" runs to both edges of the panel while everything else has a margin.

The frame (side margin, room under the head, gap between blocks) belongs to the kit, built from tokens; a panel does not set its own.

**Blocked by:** None (can start immediately)

**Status:** done 2026-12-24, merged into local main

- [x] The first block of all four panels starts the same distance under the head
- [x] Fields, cards and action rows of a panel share one left and one right edge; "Time" starts at the left edge; From and To stay two fields, and the room of their × (always kept, so typing moves nothing) ends at the right edge
- [x] A pressable row that stands alone in a panel has its hover ground inside the margins, with corners; rows inside a card still reach the card's edges
- [x] Highlights with no rule says "No rules yet." and has one "New rule" button, the one in the head (this takes back the second button that `responsive-and-hints/07` added; note it there under Comments)
- [x] No size or margin written by hand in a feature for this; the Widget Book shows the frame
- [x] A headless test compares the edges and the first block's place across the four panels
- [x] `scripts/check_layout.sh` passes

## Comments

2026-12-24. From a review of five screenshots, then the source; the app was not run. The kit had uncommitted changes in the checkout that day: commit or merge them before starting.

2026-12-24. Design accepted by the user: https://claude.ai/artifact/KnFh9GAu2x1sDAZZuYPFUH (private to them). Side margin and room under the head 10 pt, gap between blocks 6 pt. From and To in one box was tried and turned down.

2026-12-24. Done: `kit::dock_body` and `.in_dock()`; the lists of Columns, Highlights, Text Highlights and Patterns are cards now. Test: `tests/views/dock_frame.rs`. The related tests pass; the look was not seen in the running app.
