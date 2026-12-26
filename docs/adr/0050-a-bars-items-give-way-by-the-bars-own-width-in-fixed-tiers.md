# 0050. A Bar's Items Give Way By The Bar's Own Width, In Fixed Tiers

## Context

The status bar of a Log Space and of a Device kept empty slots so that nothing moved as numbers ticked (`ui-tokens-layout-shift/14`): a 140 pt Follow slot, a 173 pt line info, a 176 pt Device state. In a wide bar this left dead space; in a narrow one every item was `flex_none` and overflowed, because only the note could shrink. The window had no minimum size. The Log Space bar and the Device bar were two separate builders with different rules.

## Decision

**Measure the bar, not the window.** The bar's width is read with `on_layout` into a signal. The status bar sits under the docks and the center, so its width is often far less than the window's.

**Fixed tiers.** The bar has four tiers by width (Full ≥ 900 pt, Medium ≥ 720, Narrow ≥ 560, Tight below), with the thresholds as constants in one place. At each tier an item shows its full form, a compact form (text → icon, text → dot) or nothing, in the order the bar's ticket lists. Long text with no compact form is cut with "…". Always kept: the dock buttons, the state or counts the bar is about, and the buttons at the right end. A button is never cut.

**Stability.** What ticks every second keeps its place (tabular digits, a min width by the digits shown). What changes only with the context (Static ↔ Live, a Line Selection) may move once.

**One frame.** The Log Space bar, the Device bar and the dock-only bars share one frame and one set of tiers; each context only says what goes in its left and right regions.

**A compact item loses no meaning.** It keeps its full accessibility label, its tooltip and its test id.

**A note with a button** (Undo, an action) outranks the state and the Filter chip; a text-only note shrinks first.

**A minimum window width** of 720 pt.

## Consequences

- ADR-0047 is unchanged: the controls still come from nsh-base; only where they sit and when they shrink is ours.
- Ticket 14's "no layout shift" stays true for ticking numbers, but no longer holds across a change of tab kind.
- A new item in a bar must be given a place in each tier, and a test checks that what shows at a tier fits in its threshold.
- Other panels that overflow when narrow (right dock, Bottom View, toolbar) are not covered; each needs its own decision.
- The toolbar of a Device's Files is covered since 2026-12-26: it measures itself, and below widths of its own (`kit/bar_tier.rs`) Upload, Download and Switch to Wi-Fi are icons. With text so large that the icons do not fit, they go on to a second row.
- The tier numbers and the 720 pt minimum are a first guess to be confirmed by measuring.
- The status bar no longer says that a Filter is on (2026-12-23): the Filter chip is gone, so where this ADR names it, only the state is meant. With the right dock hidden, no sign of an active Filter is left in the bar.
