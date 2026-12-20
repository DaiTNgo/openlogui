# 02: Spacing through nsh-core builders (`.gap_1p5()`), drop `sp`

**What to build:** Every `.gap(px(sp::X))`, `.p(px(sp::X))`, `.px/.py/.pt/.pb/.pl/.pr/.m*(px(sp::X))` in `crates/log_nsh/src` becomes the matching `nsh-core` step builder, with the same value: `XXS` 2 → `_0p5`, `XS` 4 → `_1`, `SM` 6 → `_1p5`, `MD` 8 → `_2`, `LG` 10 → `_2p5`, `XL` 12 → `_3`, `XL2` 14 → `_3p5`, `XXL` 16 → `_4`, `XXXL` 20 → `_5`, `SECTION`/`HUGE` 24 → `_6`. `HAIR` (1) and `TINY` (3) have no step and stay as one named exception each. Then `sp` is removed from `kit.rs` (except those two).

**Blocked by:** 01 (resolved)

**Status:** needs-triage

Research: `01-evaluate-tailwind-builders-and-tokens.md` (the builder steps are a fixed 4 pt table; `sp` is that table minus two steps). About 1,399 `px(sp::` sites.

- [ ] No value changes: a before/after check that every converted call sets the same points (a script mapping `sp::X` to its step, and a test or grep that no `sp::` use is left but HAIR/TINY)
- [ ] Done in mechanical steps, one pattern per method (`gap`, `p`, `px`, `py`, …), each leaving the app compiling and the related tests green
- [ ] `sp` constants other than HAIR and TINY are gone; `no_literals` still green
- [ ] Constants derived from `sp` (`PAD_LG = XXL`, `HUGE = SECTION`, `size::FIELD_INSET` math) are handled: replaced by the step or kept with a reason
- [ ] Parallel-agent rule: code and commit only; the owner runs tests

## Verified counts (4 read-only agents, 2026-12-20; nothing built)

Uses outside `kit.rs` (kit.rs has a few more of its own): HAIR 3, XXS 72, TINY 31, XS 246, SM 390, MD 366, LG 180, XL 103, XL2 50, XXL 16, XXXL 5, SECTION 10. Twelve of fourteen `sp` constants map to a builder step exactly (the aliases `PAD_LG` and `HUGE` just follow their target).

Methods that carry them (direct `px(const)`): `gap` 450, `px` 333, `h` 253, `py` 130, `pt` 98, `mt` 62, `w` 48, `pb` 48, `pr` 46+5, `p` 44, `mx` 37, `pl` 34+21, `mb` 23, `ml` 16, `my` 13, `left` 11, `right` 10, `mr` 7, `min_h` 7, `top` 6+9. Every one of these has a step builder (`style_helpers!` generates `name_<step>()` for `p* m* gap* w h size min_* max_* top right bottom left start end inset basis`).

What the builders do NOT cover, and what to do with it (use what nsh has; do not add a constants module):

- Fixed `px(0.0)` is covered: `.min_w_0()`, `.top_0()`… (about 500 sites use `px(0.0)`). `px(1.0)` is covered only for borders (`border_1`, `border_{t,b,l,r}_1`).
- No step for 1 pt, 3 pt (`HAIR`, `TINY`), no negative steps (about 15 sites: `bottom/view.rs` 33–35, 439, 519, 521, 322; `tab_bar.rs` 412–413; `devices/dock.rs` 254; `devices/files.rs` 1822), no fractions (`ICON_BEARING` 1.5). Keep the length form at the call site with the guard's own opt-out, `// token-ok: no <1pt|negative|3pt> step builder`, not a shared constant.
- Computed geometry stays code, not a token: `FIELD_INSET`, `MONO_CHAR_W`, `CAP_CHAR_W`, `TREE_INDENT`, `ROW_H - 8.0`, `BTN_SM - ICON`, widths from the data font, `bookmarks_image.rs` pixel math (about 60 expressions; the agent's list is the starting point).
- Conditionals inside `px()` (`if close { SM } else { XL }`, 7 sites) become `if`/`when` choosing between two builders.
- `ruler_lens.rs` uses `relative(frac)` for fractional geometry; no builder.
- About 190 local `const X: f32 = <number>` outside kit.rs are off the 4 pt scale (card widths 400/420/520/560/680, paddings 9/13/18, rows 17/18/22); about 80 are already `token-ok`. Not part of this ticket.

## Owner decision (2026-12-20): no hard-coded values except negatives

This replaces the "keep the length form with `token-ok`" advice above. Every positive length comes from a builder step; the only literals left are **negative offsets** (no negative step builder), kept at the call site with `// token-ok: negative offset, no step builder`.

- `HAIR` (1 pt) and `TINY` (3 pt) snap to a step: HAIR → `_0` or `_0p5` (2 pt), TINY → `_0p5` (2) or `_1` (4); pick per site (a separator line stays a border: `border_1`, `border_{t,b,l,r}_1`). Check each of the 3 HAIR and 31 TINY sites on screen.
- `ICON_BEARING` 1.5 and the sums built from it (`view_bar.rs` 47: 2.5 pt) snap to a step.
- Computed geometry (`FIELD_INSET`, `ROW_H - 8.0`, `BTN_SM - ICON`, …) is re-expressed so each part is a builder step (padding steps, `size_*`/`h_*`, flex centering) instead of arithmetic on constants; where it depends on the data font (`MONO_CHAR_W`, `CAP_CHAR_W`, `TREE_INDENT`, column widths, `bookmarks_image.rs` pixel math) it stays computed from the user's font and is not a design token (no literal in it).
- The roughly 190 local off-scale `const X: f32` (card widths 400/420/520/560/680, paddings 9/13/18, rows 17/18/22) are snapped too, in follow-up tickets by area (not in this one); `token-ok` lines other than negatives go away as they are migrated.
- `no_literals` ends with the single opt-out reason "negative offset".
