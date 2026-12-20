# 07: Font size through `text_*` presets, drop `font` sizes

**What to build:** Every `.text_size(px(font::X))` becomes a preset: XS 10.5, CAP 11, SM 11.5 → `text_xs` (12); MONO 12 → `text_xs`; MD 12.5 and LG 13 → `text_xs` or `text_sm` (14); TITLE 14 → `text_sm`; HERO 18 → `text_lg`. The log rows keep the user's data font size (`data_font::size()`), not a preset.

**Blocked by:** None

**Status:** ready-for-agent

Rule (owner, 2026-12-20): no hard-coded values; the only literals left are negative offsets with `// token-ok: negative offset`. Use the `nsh-core` builders as they are; do not add constants. Research and counts: tickets 01 to 04. Parallel-agent rule: code and commit only, the owner runs tests.

- [ ] No `font::` size constant left (about 700 `text_size(px(font::` sites); the data-font size stays the user's setting, applied as a length from `data_font`, not a literal
- [ ] The presets add a default line height (16, 20, 28). Where a row or control must not change height, set `.line_height(..)` from a builder-sized value or fix the container height with a step builder; the 5 existing `.line_height(px(..))` sites are re-expressed
- [ ] `MONO_CHAR_W`, `CAP_CHAR_W`, `TREE_INDENT` (char widths) are recomputed from the new sizes (derived from the preset size, no literal 7.3/12 ratios in design code; the Plex Mono advance ratio is a font fact, kept as one named font constant next to `fonts`)
- [ ] Screen check: Main View rows, Column Header, docks, Bottom View, Settings. Pick another preset where a surface looks wrong, never a constant
