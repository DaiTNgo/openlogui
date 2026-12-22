# 02: Width tiers from the bar's own width

**Status:** ready-for-agent

**Blocked by:** 01

**What to build:** The frame writes its measured width into a signal with `on_layout` and exposes a tier (Full ≥ 900, Medium ≥ 720, Narrow ≥ 560, Tight < 560) to the bars. The thresholds are constants in one place. Items choose their full or compact form with `dynamic` on the tier.
- [ ] One `BarTier` signal per bar, derived from width, with the thresholds in one module
- [ ] A change of tier remakes only the items that differ
- [ ] A harness can set the width and read the tier

## Comments
