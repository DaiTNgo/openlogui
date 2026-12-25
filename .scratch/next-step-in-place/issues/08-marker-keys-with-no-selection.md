# 08: M, H and Color… with no text selected

**What to build:** "Select some text in a line first" shows at the selected line, not in the status bar.

**Severity:** low: only while learning the keys. **Blocked by:** 01.

**Status:** done

`marks/markers.rs:248`, `:278`, `:455`. The eyes are on the rows, so the key seems to do nothing.

- [x] The note of 01 at the selected line; the status bar when no line is selected or it is out of sight
- [x] No row moves, and the next Command key, Esc or scroll takes the note away
- [x] A test in `views`

## Comments

2026-12-25. Done, on branch `claude/next-step-in-place`. A key with no Command of its own leaves the note, which then goes after six seconds: nsh has no way to hear any key. Tests cover the note, the next Command's key and Esc; the scroll and the line out of sight are not covered by a test. Not looked at in the running app.
