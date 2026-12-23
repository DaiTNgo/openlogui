# Status bar: no dead space, responsive by its own width

**Status:** ready-for-agent

## Problem

The status bar of a Log Space and of a Device keeps empty slots (Follow slot 140 pt even on a Static tab, line info at least 173 pt, Device state `STATE_W` 176 pt). Those came from ticket `ui-tokens-layout-shift/14` (nothing may move as numbers tick). When the bar is narrow, nothing gives way except the note (toast): the other items are `flex_none` and overflow. The window has no minimum size.

## Decisions (grilling 2026-12-22)

1. Design for the bar's own width (measured with `on_layout`), not the window's. Narrowest case: 560 pt.
2. Numbers that tick every second keep their place; what changes only on a context change (Static ↔ Live, a Line Selection) may move once. Error/Warning counts: tabular digits, min width by the digits shown now.
3. Give way by tiers (`dynamic` swaps full ↔ compact), plus `…` cut for long text with no icon form.
4. One shared frame `[docks] │ [left, shrinks] ── spacer ── [right, kept]` for the Log Space bar, the Device bar, and the dock-only bars (Settings, Log Format, Command, Compare, start page).
5. A compact item keeps its full `accessibility_label`, tooltip and `test_id`.
6. Tier thresholds are hand-set constants in one place; a test checks the items shown at each tier add up to less than its threshold.
7. Window `min_size`: 720 pt wide.
8. Order of giving way, Log Space bar: Follow (text → icon), Log Format (hidden), state (dot + short text → dot), Filter chip (text → icon), info (drop "lines"). Δt is its own chip and goes first. Always kept: docks, errors/warnings, info, `⌘J`.
9. Order, Device bar: "Changes apply on the next connect" (moves into the Settings page), address (`…`, then hidden), latency, transfers chip (text → icon + count). Always kept: docks, state, gear.
10. A note with a button (Undo, action) outranks state and Filter; a text-only note shrinks first.

## Not decided / assumed

- Tier numbers (900 / 720 / 560) are a start; real numbers come from measuring each item.
- 720 pt `min_size` is a guess about the Cloud PC window.
- Sizes 173 / 140 / 176 pt were worked out from code, not measured in the running app.
- Other panels that overflow when narrow (right dock, Bottom View, toolbar) are out of scope until the owner names them.

## Issues

01 shared frame · 02 width tiers mechanism · 03 Log Space bar · 04 Device bar · 05 note priority · 06 remove fixed slots · 07 window min size · 08 tests

Closes rows 2, 5, 6 of `ui-tokens-layout-shift/issues/14`. Principle recorded in ADR-0050.

## Changes after seeing it in the app (2026-12-23)

- The total line count is not drawn, on Static and Live tabs alike; only a Line Selection shows (`12 of 84`, `12 lines · Δt …`). The total is still the label of the `info` item.
- Follow has no reserved slot: it stands before the Log Format, so it grows into the gap.
- The Device bar's gear stands after the address (`fa37ca73`).
