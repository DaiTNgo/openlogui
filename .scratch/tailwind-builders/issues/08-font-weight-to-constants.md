# 08: Font weight through `FontWeight` constants

**What to build:** Replace the `font::weight` helpers (`semibold()` about 70, `medium()` 41, `normal()` 6, `bold()` 5, `regular()` 1) with `.font_weight(FontWeight::SEMIBOLD)` etc. from `nsh-core`; same values (400/500/600/700). The raw constants used in CSS font strings (`bookmarks_image.rs`) use the same `FontWeight` values.

**Blocked by:** None

**Status:** resolved

Rule (owner, 2026-12-20): no hard-coded values; the only literals left are negative offsets with `// token-ok: negative offset`. Use the `nsh-core` builders as they are; do not add constants. Research and counts: tickets 01 to 04. Parallel-agent rule: code and commit only, the owner runs tests.

- [x] No `FontWeight(<number>)` and no `font::weight` module left; one dynamic ANSI weight (`terminal.rs` 1232) maps a weight value onto the nearest `FontWeight` constant
- [x] No visual change (same numbers)
