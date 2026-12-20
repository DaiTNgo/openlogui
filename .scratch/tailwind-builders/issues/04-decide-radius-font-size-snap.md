# 04: Decide — radius, font size and off-grid sizes: snap to builders, or keep constants

**Type:** grilling (the owner decides; research is in ticket 01)

**Blocked by:** None

**Status:** resolved

The builders cannot be re-scaled (`nsh-core` 0.10.0): radius is 2/4/6/8/12/16/24/full and text is 12/14/16/18/20/24…; spacing steps are 4 pt. The app's values differ in places:

- **Radius** (app → nearest builder): `SM` 3 → 4, `MD` 5 → 6 (202 uses), `LG` 7 → 8, `XL` 8 → `lg` 8. All within 1 pt; `XS` 2 and `FULL` already match.
- **Font size**: 10.5 / 11 / 11.5 / 12 / 12.5 / 13 / 14 / 18 vs 12 / 14 / 16 / 18. Snapping makes CAP (147 uses) and SM (216) and XS visibly larger or collapses several sizes into one.
- **Component sizes off the 4 pt grid**: `ROW_H` 26 (106 uses), `BTN_SM` 22 (82), `FIELD_H` 30, `TITLE_BAR_H` 34, `BADGE_H` 18, `BOTTOM_TAB_H` 29, `DOT` 7.

Questions for the owner, one at a time:

- [ ] Radius: accept the up-to-1-pt change and use `.rounded_md()` etc., or keep `.rounded(px(const))` as a named exception?
- [ ] Font size: keep the 8 sizes (named constants) or reduce to the Tailwind presets? (The data font size is the user's own setting and is not affected.)
- [ ] Off-grid heights: snap to the 4 pt grid (26 → 24 or 28 …; the layout-shift tickets in `.scratch/ui-tokens-layout-shift/` tuned these) or keep named constants?
- [ ] Where do the kept constants live, if any, without becoming a second token system (one small module, each with a reason, ask `nsh-core` to take a scale for builders)?

The answer lists, per kind, "builder" or "named exception". Record it in the ADR of ticket 05.

## Owner decision (2026-12-20)

No hard-coded values: drop the named constants, keep the `nsh-core` builders, and set the builder values through the Tailwind theme (`"tailwind"` in `nsh.json`).

## Blocker found the same day

The builders cannot read the theme in 0.10.0. `.rounded_md()` is `rounded(px(6.0))` and `.text_sm()` looks up `PRESETS`, a static built from `tailwind::Theme::default()` (`nsh-core` `element/style.rs:503`), never from the app's `nsh.json`. Only Tailwind **classes** read the theme, and the Rust side has no class entry. So "builders with theme values" needs one of:

- [x] **A.** Snap to the default builder values now (radius 4/6/8, text 12/14/16/18, heights on the 4 pt grid). No constants, no theme; the look changes (see the lists above).
- [ ] **B.** Change `nsh-core` so builders read the app's theme (or give Rust a class entry), then set the values in `nsh.json`. The look is kept; waits on `nsh-core`.
- [ ] **C.** A now, B later: snap first, move to theme values when `nsh-core` can.

## Answer (2026-12-20): A

Snap to the default `nsh-core` builder values and drop the named constants. `nsh-core` is not the owner's, so B (builders reading the theme) is not planned; C collapses into A.

- Radius: `.rounded_xs/sm/md/lg/xl/full()`; 3 → 4, 5 → 6, 7 → 8.
- Font size: `.text_xs/sm/base/lg…()`; the 10.5 / 11 / 11.5 / 12 / 12.5 / 13 sizes move to the nearest preset. The data font size stays the user's own setting.
- Heights and sizes: the 4 pt step builders (`.h_6()`, `.size_3p5()`…); 26 / 22 / 30 / 34 / 18 / 29 / 7 move to the nearest step.
- Visible changes (font size, row and button heights) are checked on screen before they land; if one is not acceptable, that one kind is kept as a named exception with its reason in ADR 05 (ticket 05), not decided here.
- Follow-up tickets (to write): radius to builders, font size to builders, sizes to builders, each mechanical and leaving `no_literals` green.

## Verified details for the snap (4 read-only agents, 2026-12-20; nothing built)

- **Radius**: `rounded_xs/sm/md/lg/xl/full()` exist. Use counts outside kit.rs: XS 8, SM 16, **MD 229**, LG 16, XL 18, FULL 15. Exact: XS, XL (= `rounded_lg`), FULL. Off by 1 pt: SM 3, MD 5, LG 7.
- **Font size**: `.text_xs/sm/base/lg()` set the size **and a default line height** (12/16, 14/20, 16/24, 18/28), which the app does not set today (only 5 `.line_height(px(..))` calls exist). Snapping text can change row heights; check, and set `.line_height(..)` where a row must not move. Counts: XS 10.5 → 14, CAP 11 → 149, SM 11.5 → 218, MONO 12 → 208, MD 12.5 → 77, LG 13 → 29, TITLE 14 → 18, HERO 18 → 2. All sizes from 10.5 to 13 land on `text_xs` (12) or `text_sm` (14): about 490 uses change by 0.5–1.5 pt, and the app's 6 small sizes collapse into 2. `font::MONO` is the default data font size and the user can change it (`data_font`), so rows keep using the user's size and not a preset.
- **Component heights**: exact on the 4 pt grid: BTN_XS 20, BTN 24, SMALL_BAR_H 28, TAB_BAR_H 32, BOTTOM_ROW_H 36, BAR_H 44, ICON_XS 10, ICON_SM 12, ICON 14, ICON_LG 16, SWITCH_*, SCROLL_TRACK, RULER_W. Off by 1–2 pt: **ROW_H 26 (100 uses)**, **BTN_SM 22 (77)**, COL_HEADER_H 26, FIELD_H 30 (28), BADGE_H 18 (16), TITLE_BAR_H 34, BOTTOM_TAB_H 29, DOT 7.
- **Font weight**: nsh-core has `FontWeight::{THIN … MEDIUM, SEMIBOLD, BOLD …}` constants (no `font_medium()` builders). The app's `font::weight` helpers (`semibold()` about 70, `medium()` 41, `normal()` 6, `bold()` 5) become `.font_weight(FontWeight::SEMIBOLD)` etc.; no value change, helper module dropped. One dynamic ANSI weight stays.
- **Icons**: `icon(path, size)`, `dot(..)`, `box_btn(w, h, radius)` take a bare `f32` (144 sites). They pass nsh-core step values or the same snapped sizes; no builder involved.

## Owner addendum (2026-12-20)

"Drop all hard-coded values, keep only negatives" applies to radius, font size and heights too: no named exceptions, so the on-screen check of font size and heights can only adjust which builder step is chosen (for example `text_sm` vs `text_xs`, `h_7` vs `h_6`), never keep a constant. Ticket 05's exceptions table lists only negative offsets.
