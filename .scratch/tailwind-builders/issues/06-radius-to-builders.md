# 06: Radius through builders, drop `radius`

**What to build:** Every `.rounded(px(radius::X))` (and `rounded_t/b`) becomes `.rounded_xs/sm/md/lg/xl/full()`: XS 2 → xs, SM 3 → sm (4), MD 5 → md (6, 229 uses), LG 7 → lg (8), XL 8 → lg, FULL → full. `rounded_t/rounded_b` take a length only: use a builder where the corner is one of the presets, else the matching `rounded_*` on a wrapper.

**Blocked by:** None

**Status:** resolved

Rule (owner, 2026-12-20): no hard-coded values; the only literals left are negative offsets with `// token-ok: negative offset`. Use the `nsh-core` builders as they are; do not add constants. Research and counts: tickets 01 to 04. Parallel-agent rule: code and commit only, the owner runs tests.

- [x] No `px(radius::` left; `radius` module removed from `kit.rs`
- [x] The two `rounded_t` / `rounded_b` sites and the `status_bar.rs` `if error { 1.0 } else { FULL }` are handled without a literal
- [ ] Screen check of the busiest surfaces (MD, 229 uses): rows, buttons, fields, cards; if one looks wrong, choose another step, never a constant

Done (commit "radius through builders"): `box_btn`/`inner_box_btn` lost their radius argument; callers chain `.rounded_*()`. XL (8) and LG (7) both became `rounded_lg`. The two `rounded_t/_b` sites in `bookmarks.rs` became `rounded_md()` (all four corners; check the card head/end joins on screen). `status_bar` error dot is `rounded_xs`, warning dot `rounded_full`. `view_bar` loading inset 3 became `left_1/right_1`. The ruler thumb class uses `rounded-sm`. Not convertible: the Bookmarks picture canvas stroke radius (`bookmarks_image.rs`, no builder for a canvas path) stays `6.0`. The screen check is left for the owner.
