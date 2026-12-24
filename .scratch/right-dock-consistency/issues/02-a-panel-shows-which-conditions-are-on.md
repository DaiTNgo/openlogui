# 02: A panel shows which conditions are on

**What to build:** the user sees from a closed panel what is on, without opening every card. Today a folded card looks the same with and without conditions, so a Scope that drops lines can look empty.

There is also a fault: a source unticked in Sources counts as a condition of the Scope, but "Clear all" leaves the Sources ticks alone on purpose. With only that condition, "Clear all" shows and clears nothing, and nothing in the panel says why lines are missing.

**Blocked by:** None (can start immediately)

**Status:** done 2026-12-24, merged into local main

- [x] The heads of Scope and Filter say how many conditions are on, in the words Highlights uses ("N on"), and nothing at zero; hidden or focused patterns count, a Time Range counts as one in the Filter, and unticked sources count in the Scope
- [x] "off" (Scope) and "paused" (Filter) follow the count ("2 on · off", "3 on · paused"), and the cards are muted meanwhile
- [x] A folded column card says how many conditions its column has, and screen readers hear it; a card with none says nothing
- [x] Showing or hiding the count moves nothing in the card's head
- [x] While sources are unticked, the Scope panel has a line saying how many, which opens Sources ("1 source is not kept", "Sources…" at its end)
- [x] "Clear all" of the Scope shows only while it has something to clear; it still leaves the Sources ticks alone
- [x] These are counts of conditions, never of lines (how many lines pass is read in the Focus)
- [x] A Live batch does not build the cards again, and the keyboard focus in an open card stays
- [x] Headless tests: a condition set, folded and cleared in both panels; a Scope with only an unticked source shows the line and no "Clear all"

## Comments

2026-12-24. From the source; the fault was not reproduced in the running app.

2026-12-24. Design accepted by the user: https://claude.ai/artifact/KnFh9GAu2x1sDAZZuYPFUH (private to them). The card says "N on" before the room of its ×, in the primary color, muted while off or paused.

2026-12-24. Done: `kit::on_count`, `accordion_card(..).conditions(..)`, `Scope::can_clear`. Highlights says nothing at zero too (it said "0 on"). A Log Space of files read once has no Sources list: there the row says "Keep them" and ticks every source again. Tests: `dock_conditions.rs`, the end of `scope_muted_rows.rs`. Not seen in the running app.
