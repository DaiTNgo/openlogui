# 01: Write the rule down; one kit piece for a note at a control

**What to build:** the table "The rule" of the README as an ADR, and one kit builder that says a short note at a control, with at most one button.

**Severity:** high. **Blocked by:** none.

**Status:** done, on branch `claude/next-step-in-place`

Today the only way to say something without building a view is `Ws::say` (the status bar), so new code goes there by default.

- [x] An ADR in `docs/adr/` with the rule and its exceptions; `docs/agents/add-a-feature.md` points to it
- [x] A kit builder on `popover_at` (anchor, text, optional button); it floats, so nothing shifts
- [x] It does not take the keyboard focus, and is a polite live region (as `toast_view` is)
- [x] It closes on Esc, a press outside, or the anchor going away; with a button it does not time out
- [x] The same note is not also said in the status bar
- [x] An agent's call (`acting`) or a Command from the palette, which have no anchor, still use the status bar
- [x] An item in the Widget Book

## Comments

2026-12-25. The owner approved the mockup of 03, 04, 05 and 06. Order: 04, 05, 06, then 01 and 03.

2026-12-25. Done: ADR-0054, `note_at` and `hint_at` in `kit/overlay.rs`, Widget Book items. A note without a button goes after 6 s; one with a button stays. Checked by the tests; not looked at in the running app.
