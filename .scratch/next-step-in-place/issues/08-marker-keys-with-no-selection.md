# 08: M, H and Color… with no text selected

**What to build:** "Select some text in a line first" shows at the selected line, not in the status bar.

**Severity:** low: only while learning the keys. **Blocked by:** 01.

**Status:** ready-for-agent

`marks/markers.rs:248`, `:278`, `:455`. The eyes are on the rows, so the key seems to do nothing.

- [ ] The note of 01 at the selected line; the status bar when no line is selected or it is out of sight
- [ ] No row moves, and the next key press or scroll takes the note away
- [ ] A test in `views`
