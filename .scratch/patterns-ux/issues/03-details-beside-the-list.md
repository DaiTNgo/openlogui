# 03: The details of the chosen pattern, beside the list

**What to build:** pressing a row or a chip opens the details beside the list, as in the mockup (A), in place of the "Values behind ∅" panel. For the ERROR pattern of the screenshots the values of `∅2` are in sight without scrolling, and the timestamp is one line.

A fixed width of 44%, at most 520 pt, is enough here; the splitter and the narrow layout are 04.

**Blocked by:** 02.

**Status:** ready-for-human

- [x] Order from the top: text with chips and ×, actions, chart, wildcards in their three groups
- [x] Pressing a chip opens the details, marks that wildcard and scrolls to it
- [x] ↑ ↓ change the pattern shown while the details are open, and do not open them; N, ⇧N, ⏎ keep what they do
- [x] Values are read 150 ms after the last change of pattern; a reading for a pattern no longer shown is stopped, not only ignored
- [x] While they are read, the text, actions and chart already show the new pattern, and nothing jumps when the values arrive
- [x] The 5 most frequent values of a Varied wildcard, each with a bar over the lines read, count and share. Shares go through `share()`: never `0%`
- [x] Pressing a value focuses on it or stops; the row says which. A value that cannot be focused yet (06) is not a button and still has Copy value
- [x] Focus on pattern, Hide pattern, previous and next line are buttons and stay in the row menu. Hide is disabled for the same patterns as today, with the reason in its tooltip
- [x] After Hide pattern the details close; Undo brings the row back
- [x] Focus from the details does not bring a Focus Tab in front in the same column; the toast names what was focused, with Undo
- [x] "Other messages" and "(empty message)" open details without wildcards; "Other messages" has no Focus or Hide
- [x] In a Live Log Space the values do not move while they are read; when the pattern has new lines since, "Read again" is shown
- [ ] Every control is reached by Tab and has a name; × and Esc give the keyboard back to the list
- [x] "Show values" in the row menu opens the details
- [x] Headless tests: open by row and by chip, the group order, focus and stop on a value, Hide then Undo, a pattern changed while values are read

## Comments

2026-12-24. Reuse `tally_values`, `focus_on`, `hide_pattern`, `step`, `place_text` and `spark` as they are. `tally_values` has no way to stop today: it needs one.

2026-12-25. Implemented; nothing was compiled or run (parallel agents: code only). Ticked boxes are written in the code, and the tests of them (`patterns_details`, `patterns_tab`, `patterns_hover`) still have to pass. Left open until a run: "Every control is reached by Tab and has a name; × and Esc give the keyboard back to the list": the controls are focusable and named, but Tab order and Esc from inside the details are not covered by a headless test. Also look at in the app: a very long word in the pattern text wraps; nothing jumps when the values arrive; a chip scrolls to its wildcard. Since ticket 06 every value can be focused; one that could not be would be a row with no press and with Copy value.

2026-12-25. Merged into `claude/patterns-ux`; the related tests pass there (log_nsh lib and views, log_core pattern). Looked at in the app: the details beside the list, a log with and one without times and levels, light theme only. Boxes still open were not checked.
