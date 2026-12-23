# 05: Bottom View columns cut their text

**Type:** AFK. **Status:** needs-triage. **Blocked by:** None. The Terminal hints are in 07.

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

- [ ] No hard cut in any group at its least column width
- [ ] Row heights do not change on hover or tab switch
