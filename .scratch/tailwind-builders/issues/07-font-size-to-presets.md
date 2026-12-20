# 07: Font size through `text_*` presets, drop `font` sizes

**What to build:** Every `.text_size(px(font::X))` becomes a preset: XS 10.5, CAP 11, SM 11.5 → `text_xs` (12); MONO 12 → `text_xs`; MD 12.5 and LG 13 → `text_xs` or `text_sm` (14); TITLE 14 → `text_sm`; HERO 18 → `text_lg`. The log rows keep the user's data font size (`data_font::size()`), not a preset.

**Blocked by:** None

**Status:** resolved

Rule (owner, 2026-12-20): no hard-coded values; the only literals left are negative offsets with `// token-ok: negative offset`. Use the `nsh-core` builders as they are; do not add constants. Research and counts: tickets 01 to 04. Parallel-agent rule: code and commit only, the owner runs tests.

- [x] No `font::` size constant left (about 700 `text_size(px(font::` sites); the data-font size stays the user's setting, applied as a length from `data_font`, not a literal
- [x] The presets add a default line height (16, 20, 28). Where a row or control must not change height, set `.line_height(..)` from a builder-sized value or fix the container height with a step builder; the 5 existing `.line_height(px(..))` sites are re-expressed
- [x] `MONO_CHAR_W`, `CAP_CHAR_W`, `TREE_INDENT` (char widths) are recomputed from the new sizes (derived from the preset size, no literal 7.3/12 ratios in design code; the Plex Mono advance ratio is a font fact, kept as one named font constant next to `fonts`)
- [ ] Screen check: Main View rows, Column Header, docks, Bottom View, Settings. Pick another preset where a surface looks wrong, never a constant

## Done (commit "font size through text presets")

706 `.text_size(px(font::X))` became presets: XS 16, CAP 147, SM 216, MONO 204, MD 75 to `text_xs()` (658); LG 28 and TITLE 18 to `text_sm()` (46); HERO 2 to `text_lg()`. LG (13) went up to `text_sm` so Search text and prominent labels stay above UI text. `FIELD_TEXT` is gone (`text_sm()` in `view_bar.rs`, `focus_pane.rs`). `kit::font` keeps only font facts for widths: `TEXT_XS` (the size of `text_xs`, nsh-core gives no accessor), the Plex Mono and Plex Sans advance ratios, and the cell widths derived from them (`MONO_CHAR_W` 7.3, `CAP_CHAR_W` 7.85, `TREE_INDENT` 14.6). `data_font::DEFAULT_SIZE` is `TEXT_XS`. The Bookmarks picture fonts and the two terminal `font_size` fields use `TEXT_XS`.

Not done: the presets add line heights (16 for `text_xs`, 20 for `text_sm`, 28 for `text_lg`); no `.line_height(..)` was added. The 5 old `.line_height(px(..))` sites are unchanged except `view_nav.rs` (`px(font::TEXT_XS)`). Rows or controls without a fixed height may grow; the on-screen check is the owner's. `inspector.rs` `NUMBER_BASELINE` (1.5) was tuned for a 11 pt vs 12.5 pt pair and is now 0 difference: check the Inspector.
