# 03: The view bar has no order of giving way

**Type:** AFK. **Status:** resolved. **Blocked by:** None (better after 01).

`view/bar.rs`: Search has `SEARCH_MIN_W` 300, Go to time 186 (min 120), and the rest is fixed. When they do not fit, the end of the bar goes under the right dock.

- 720: Search is cut hard; its ↑ ↓, history and `.*`, and Go to time, are hidden (`shots/log-view-720.png`).
- 960: Go to time, Sources, Terminal and "Drop them now" go under the dock (`shots/log-view-960.png`); "Drop them now" overlaps Sources by 30; the Scope chip is crushed to 4.
- 1280: Go to time still overflows in a Logcat Log Space.

**Do:** tiers by the bar's own width, with `kit/bar_tier.rs` as the status bars do (ADR-0050). Order of giving way: Sources and Terminal become icons; Go to time becomes an icon that opens its field; the Scope chip becomes icon + count; Search shrinks last and keeps ↑ ↓ and its count. "Drop them now" is a decision and never hides. Each icon has a tooltip and an accessible name.

- [x] Nothing is under the dock and nothing overlaps from the bar's width at 720 up (tested from 900 down to 360)
- [x] A Logcat Log Space with "Drop them now" is one of the tested cases (`tests/views/view_bar_tiers.rs`; written)
- [x] The bar's height does not change between tiers (fixed at `BAR_H`; asserted by the tier tests)

## Comments

2026-12-23: Implemented without any cargo run (parallel sessions write code only), so nothing is compiled or tested.
Tiers: under Full, Terminal and Sources are icons; under Medium, Go to time is an icon whose field opens over its neighbors (one input in every form, so text and focus stay; Ctrl+G and Escape work); under Narrow, the Scope chip is icon + count, "Drop them now" reads "Drop" (full name and tooltip) and the gaps tighten. A Search field under 230pt drops its icon, History and Regex (Regex stays while on).
Still to check: run `views` (`view_bar_tiers`, `scope_muted_rows`, `search_history`, `go_to_time`, `no_own_looks`) and `live`; look at the app at 720/960/1280; a Terminal Log Space that also follows files at 360 has the least room and no test.

2026-12-23, after the merge (`claude/resp-integration`): the tier tests pass. The compact bar was seen in the app; the Logcat case only in tests.
