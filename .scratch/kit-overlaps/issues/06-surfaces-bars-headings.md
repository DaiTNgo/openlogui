# 06: Surfaces, bars and headings from one base

**Type:** AFK. **Status:** done 2026-12-22. From the review of 2026-12-22 (`../README.md`).

- [x] `card`, `popover_card` and `dialog_surface` write the same corners, edge and ground; two edge colors (`border`, `sep()`). One private `surface()`; decide if a dialog's edge really differs
- [x] `small_bar` and `small_toolbar` are the same style twice: one function that styles both
- [x] `dialog_title` only calls `heading` (16 and 10 calls). Keep the name if a dialog's title may change on its own one day, else one name
- [x] `pill` is used only by `removable_chip`: private, or part of it
