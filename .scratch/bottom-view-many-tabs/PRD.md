# The Bottom View's tab row with many tabs

Status: ready-for-agent
Found: 2026-12-25, from a user's screenshot (Bookmarks 8 … 14 and on), then the source and a headless run at 5a738ab6.

## What goes wrong

Headless, window 1300 wide (tab row 730), 13 Bookmarks lists, the Focus Tab open:

1. **The open tab disappears.** In `group_box` (`shell/bottom_view.rs`) only the open group may shrink (`flex_shrink(1.0).min_w(0)`); every other group is `flex_shrink_0`. So the group the user works in pays for the tabs of the others: its box is squashed to its borders. That is the lone line at the left of the screenshot.
2. **Its buttons lie over the next group.** They are `flex_shrink_0` in a box of no width: `new-focus-tab` was drawn at x 266..288, on `fp-bookmarks-8` (267..380).
3. **Groups after it cannot be reached.** Only the open group scrolls. Patterns and the Inspector were pushed out of the row, with no scroll, no menu and no sign that they exist (⌘I and the Palette still open them).
4. **The open tab is not brought into sight.** + made list 21 at x 1941..2061, in a row that ends at 980. Same after ⇧⌘B, a Command, or a start with a far list open. The top tab bar does this right (`InSight` in `shell/tab_bar.rs`).
5. **Nothing says there is more.** The scroll of a box has no bar, no fade, no count.
6. **Lists pile up.** They are the whole app's and kept over restarts, + makes one at every press, and the number only grows ("Bookmarks 8" as the first tab). Names like that do not tell which one to open.

## Decisions

- Groups, boxes and their order stay (ADR-0034, spec `bottom-view-tab-row`). One line of tabs; no wrapping to a second row (it would move the log under it).
- **A group left folds to its name** (the user, 2026-12-25). In each column only the open group shows its tabs and buttons; every other group is one tab with the group's name. So the tabs of a group never cost another group room.
- The open tab and its group's buttons are always whole and in sight. The open group with many tabs scrolls inside its own box.
- The price, taken knowingly: opening another group moves the boxes of that row. Hover, and switching tabs inside a group, still move nothing.
- What is out of sight is listed by a button in that box, as VS Code, JetBrains IDEs and browsers do for tabs that do not fit.
- Tabs keep their width and name: no squeezing to a few letters.

## Turned down

- **Wrap to several rows**: takes height from the log, and moves it whenever a tab is made or closed.
- **Shrink every tab like a browser**: "Bookmarks 12" cut short is "Bookma…", the same for all.
- **Every group keeps its tabs, those with many shrink and scroll** (the first proposal): several scrolling boxes in one row, and tabs of groups nobody is working in.
- **A vertical list of tabs**: takes width from the log lines in every column.
- **One Bookmarks tab with its lists inside the body**: the cleanest for a great many lists, but it takes away direct tabs from people with two or three. Look again if ticket 03 is not enough.

## Tickets

01 a group left folds to its name · 02 the open tab in sight · 03 "All tabs" button · 04 unused Bookmarks lists. Do 01 first; 02 and 03 build on it.

From the review of 2026-12-25: 05 the strip moves only when it should (bugs) · 06 `TabStrip` simpler · 07 list rules out of the screens · 08 the tabs built in one place · 09 small gaps. 05 first; 06 and 07 before 08.

## Design

2026-12-25, accepted by the user the same day: https://claude.ai/artifact/Qda77CMkJcHNADby9JkS3h (private to the user). Three screens: Focus open, Bookmarks open with 13 lists and the "All tabs" menu, a narrow column.
