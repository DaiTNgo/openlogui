# 19: Guard: no new look in a feature

**Type:** AFK. **Status:** ready-for-human (done 2026-12-22 on `claude/kit-leftovers`). **Blocked by:** 10, 11, 13, 14, 15, 16, 17, 18. From the review of 2026-12-22 (source read, not run).

`no_literals.rs` stops a raw number, but a named constant with `token-ok` passes it: 123 such marks in 41 files, many for the same value. The rule wanted (2026-12-22): a component is written once, in `kit/`, from tokens and nsh builders; not again in a feature, and not with its own sizes.

- [x] A per-file ratchet test, as `no_literals.rs` (the count can only go down), outside `kit/`, for: a surface or control drawn by hand (`rounded_*` with `border_1` or `bg` on a `view()`), `token-ok` marks, `text(..).font_family(sans())`. The one for `.on_press(` on a bare `view()` is in ticket 12
- [x] Domain drawing is exempt by name, with its reason: log grid, Overview ruler, Ruler Lens, Trace waterfall, `spark`, QR code, Terminal
- [x] Each remaining `token-ok` is a size only that screen has; the same value in two files goes to `kit/sizes.rs`
- [x] The rule in `docs/agents/add-a-feature.md` and ADR-0047; R13 of ADR-0048 lists the kinds now in `kit/` (`row_focus` is still not on it)

## Result, 2026-12-22

`token-ok` marks outside `kit/`: 123 before the work, 100 after the move, 69 now. A value with one meaning in several files is a token (`size::NAME_W`, `NAME_SM_W`, `LINE_XS` / `LINE_SM` / `LINE_LG` / `LINE_MONO`, `DOT_SM`); offsets use `sp`. The 69 left are a size of one screen, a time, a ratio or a hash; some share a number by chance (360, 96, 64) and mean different things.
