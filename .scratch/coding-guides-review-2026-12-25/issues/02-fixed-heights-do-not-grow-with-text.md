# 02: Fixed heights do not grow with the text

Status: done, in local main (`ccddda6d`, 2026-12-25); not looked at in the app

**Type:** task. **Blocked by:** 01

Guide: containers grow with their text (minimum heights and padding); one that mixes scaled text with a fixed size says why it does not grow.

## What happens

The kit's boxes have fixed heights: `BADGE_H` 18, `BTN_XS` 20, `BTN_SM` 22, `ROW_H` 26, `SMALL_BAR_H` 28 and more (`kit/sizes.rs`), set with `.h(px(..))` on about 130 lines (some hold no text). `text_xs()` has a 16 pt line. At 110%, the largest setting, that is 17.6 pt and fits; the user looked at 110% and it was fine (`nsh-0-11/08`). Windows can ask for up to 225%:

| System size | Line of `text_xs()` | Does not hold it |
|---|---|---|
| 125% | 20 pt | badges |
| 150% | 24 pt | badges, `BTN_XS`, `BTN_SM` |
| 175% | 28 pt | also `BTN`, list rows, fields of `ROW_H` |

Worked out from the constants, assuming the line box scales with the font. Not seen on screen.

## Question

How far should the app follow the system's size?

- **A (recommended):** heights that hold text grow in the kit, all from one function (`max(1.0, font_scale())`), as `row_h` does. One place to change, but the bars get taller and the `text_fits` guard must also run at 1.5.
- **B:** support up to a named limit (say 125%), and document it in an ADR. Less work; people who need more get clipped text or smaller text than they asked for.

## Done when

- [x] The choice is recorded.
- [x] `tests/views/text_fits.rs` also walks the main screens at the largest size supported, and checks height as well as width (today it checks a cut on the right, not below).

## Decision (2026-12-25)

A. By the owner's rule for open UX choices (follow the widely adopted standard): WCAG 2.2, 1.4.4 Resize Text asks for text up to 200% with no loss of content. Heights that hold text grow with `max(1.0, font_scale())`; the size to test at is 1.5, and 2.0 must not clip text in the main bars and rows. At 1.0 nothing moves.

## Comments

2026-12-25: Commit 8184e2df. `size::text_h` in the kit. `text_fits` walks at 1.5 (width and height) and 2.0 (height). Fixed widths do not grow: the 1.5 walk may list texts cut sideways on its first run. Not grown: the Ruler Lens box, scroll areas with a largest height, dialog sizes, the Bookmark image.

2026-12-25, tested (6322d80e): Tests pass, at 1.5 and at 2.0. The walk at 1.5 found one real fault: the title of a head picker ("No template") lay 23 pt over New rule; it gives way now (`kit/fields.rs`).

2026-12-25: All 1208 tests of log_nsh passed on `c12053a0`; the merge itself, with what main got after that, was only compiled.
