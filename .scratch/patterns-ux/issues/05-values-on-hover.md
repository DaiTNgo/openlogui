# 05: Values on hover of a chip

**What to build:** resting the pointer on a `∅` in the list says what is behind it, without choosing the pattern.

**Blocked by:** 03.

**Status:** ready-for-agent

- [ ] The card has the name, then up to 3 values with shares and "+n more"; "always …" or "different on every line" for the other two kinds
- [ ] It is read only after the tooltip's usual wait; moving across chips starts no reading. Leaving stops it
- [ ] "Reading…" is shown until the values are there; the card keeps its width
- [ ] The values of the last few patterns read are kept until the counted lines change, and the details use the same ones
- [ ] The keyboard's focus on a chip shows the same card; Esc closes it
- [ ] The chip's card takes the place of the row's first-line tooltip: never both
- [ ] Headless tests beside `patterns_hover.rs`

## Comments

2026-12-24. Reading can take up to 100 000 lines per pattern. Three values need fewer, but a smaller sample would give other shares than the details, so both use one reading.
