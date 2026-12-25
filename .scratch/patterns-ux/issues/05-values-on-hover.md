# 05: Values on hover of a chip

**What to build:** resting the pointer on a `∅` in the list says what is behind it, without choosing the pattern.

**Blocked by:** 03.

**Status:** ready-for-human

- [x] The card has the name, then up to 3 values with shares and "+n more"; "always …" or "different on every line" for the other two kinds
- [x] It is read only after the tooltip's usual wait; moving across chips starts no reading. Leaving stops it
- [x] "Reading…" is shown until the values are there; the card keeps its width
- [x] The values of the last few patterns read are kept until the counted lines change, and the details use the same ones
- [x] The keyboard's focus on a chip shows the same card; Esc closes it
- [x] The chip's card takes the place of the row's first-line tooltip: never both
- [ ] Headless tests beside `patterns_hover.rs`

## Comments

2026-12-24. Reading can take up to 100 000 lines per pattern. Three values need fewer, but a smaller sample would give other shares than the details, so both use one reading.

2026-12-25. Implemented in `focus/patterns/peek.rs`; ticked boxes are written, not compiled or run. The test is written (`tests/views/patterns_peek.rs`) and stays open until it passes. While a card is open its row of the list is not drawn again (a Live recount would take the card away). Within NSH's grace period the next chip shows, and reads, at once, as any tooltip does.

2026-12-25. Merged into `claude/patterns-ux`; the related tests pass there (log_nsh lib and views, log_core pattern). Looked at in the app: the details beside the list, a log with and one without times and levels, light theme only. Boxes still open were not checked.
