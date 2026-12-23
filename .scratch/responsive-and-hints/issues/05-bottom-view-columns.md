# 05: Bottom View columns cut their text

**Type:** AFK. **Status:** needs-info. **Blocked by:** None. The Terminal hints are in 07.

A split column is narrow even in a wide window.

| Where | Seen |
|---|---|
| `settings/inline.rs` "All Log Spaces", "Change in Settings" beside Search Highlight | Cut hard by 54 and 117, at 1280 too |
| Inspector time band ("Since first line", "Since previous line", "… of its module") | Cut by 100-120 at 1280 in a split column |
| Bookmark card file and time | Crushed to 19-32: `api.log` and `10:00:01` cannot be read, at 1280 too |
| Bookmarks target strip | 1280: its text overlaps the card's file by 99, "Done" overlaps "Adding here" by 12. Check on screen: the strip may be meant to lie over the cards |
| `view/focus_lines.rs:178` `fp-notice` | The empty text is cut by 186 |
| Inspector tab | Overflows by 19 |

**Do:** the link pair wraps to its own line; the time band stacks into one column; a Bookmark card puts file and time on their own line, file shrinks with "…", time never; the empty text wraps.

- [ ] No hard cut in any group at its least column width (open: nothing was run, and the Inspector tab's 19 pt was not found by reading)
- [x] Row heights do not change on hover or tab switch

## Comments

2026-12-23. Code written, not compiled or run (parallel sessions: code and commit only).

- Search Highlight: the Find bar wraps, so the switch with "All Log Spaces · Change in Settings" and the count go to a second line. The count keeps 80 pt, so it never wraps by itself as it ticks.
- Time band and Process band: the value goes under the label where the two do not fit; the process name is cut with a tooltip.
- Bookmark card, narrower than 520: number and buttons, then file · range · time, then the note. Only the file (and an agent's name) is cut. The PNG export draws the same three rows.
- The target strip lies over the cards on purpose (`target_strip`'s own comment), so "Adding here" under "Done" is by design. Its hint gives way first (ticket 07).
- The Focus Tab's notice: it sits inside the box of the rows (below the header, however tall the Find bar is), and `kit::empty_state` gives its words the whole width, so they wrap and are centered line by line.
- Open: the Inspector tab overflowing by 19. Nothing in its code explains it; run the width probe again.
- New test `tests/views/bottom_narrow.rs` (260 / 220 / 360 pt columns).

2026-12-23, after the merge (`claude/resp-integration`): tests pass. Open: the 19 pt of the Inspector tab in a split column was not measured again.
