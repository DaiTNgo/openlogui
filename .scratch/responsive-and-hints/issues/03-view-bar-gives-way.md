# 03: The view bar has no order of giving way

**Type:** AFK. **Status:** needs-triage. **Blocked by:** None (better after 01).

`view/bar.rs`: Search has `SEARCH_MIN_W` 300, Go to time 186 (min 120), and the rest is fixed. When they do not fit, the end of the bar goes under the right dock.

- 720: Search is cut hard; its ↑ ↓, history and `.*`, and Go to time, are hidden (`shots/log-view-720.png`).
- 960: Go to time, Sources, Terminal and "Drop them now" go under the dock (`shots/log-view-960.png`); "Drop them now" overlaps Sources by 30; the Scope chip is crushed to 4.
- 1280: Go to time still overflows in a Logcat Log Space.

**Do:** tiers by the bar's own width, with `kit/bar_tier.rs` as the status bars do (ADR-0050). Order of giving way: Sources and Terminal become icons; Go to time becomes an icon that opens its field; the Scope chip becomes icon + count; Search shrinks last and keeps ↑ ↓ and its count. "Drop them now" is a decision and never hides. Each icon has a tooltip and an accessible name.

- [ ] Nothing is under the dock and nothing overlaps from the bar's width at 720 up
- [ ] A Logcat Log Space with "Drop them now" is one of the tested cases
- [ ] The bar's height does not change between tiers
