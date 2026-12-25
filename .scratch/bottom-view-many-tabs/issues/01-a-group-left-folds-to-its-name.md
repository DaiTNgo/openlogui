# 01: A group left folds to its name

Status: done
Type: task
Blocked by: none

**What to build:** in each column's tab row only the open group shows its tabs and buttons. Every other group is one tab with its group's name ("Focus Tab", "Bookmarks", "Patterns", …), however many tabs it has.

- "Left" means another group of the same column was opened. A press in the Main View, a dock or another column folds nothing: each column keeps its own open group unfolded.
- A press on a folded group opens it on the tab that was open in it last.
- The name only, no number: "Bookmarks 13" would read as the list of that name. The tooltip and accessible name say the rest ("Bookmarks: 13 lists, Checkout errors open").
- A folded group is dragged and long-pressed as today; its right click gives the places menu. No ×, no middle click close, no rename on it.
- The open group shrinks and scrolls its tabs in its box, its buttons pinned at the right end; its least width is one tab plus its buttons. Folded groups do not shrink.
- When even that does not fit (a narrow column, many groups), the whole row scrolls sideways. Nothing overlaps and nothing is unreachable.
- The change is at once, with no animation of widths: the box pressed must not slide under the pointer for a while.

**Watch out:**
- A press that opens a group redraws the row and can move the pressed box. The press, a double click and a long press must not act on what slid under the pointer (a double click on a folded Bookmarks must not start a rename or press a tab's ×).
- A drag is weighed against `Bottom::group_at` and `bar_at`, measured on layout: measure again after a fold and after a row scroll.
- The spec `bottom-view-tab-row` says switching the open tab moves nothing: now that holds inside a group only. Its scenario "Ba Focus Tab và hai danh sách" changes too, and so do CONTEXT.md (Bottom View) and tests that press a tab of a group that is not open.

- [x] Headless, 13 lists, row 730 wide, Focus Tab open: the Focus Tab, its buttons, "Bookmarks", Patterns and the Inspector are whole; no two overlap
- [x] The same with Bookmarks open, and with the column at its least width
- [x] Two columns: opening a group in one folds nothing in the other
- [x] A press on folded Bookmarks opens the list that was open last
- [x] Hover, and switching tabs inside a group, move nothing
- [x] A group dragged in a scrolled row lands where the preview shows
- [x] `bottom_no_shift`, `bottom_narrow` and `bottom_view` tests pass; spec and CONTEXT.md updated

## Comments

2026-12-25. To reproduce today's bug: write `lists\t8 9 … 20` and `list\t20` in `bottom_tabs.tsv` of the test's config folder before the app starts.
2026-12-25. Rewritten: folding is the user's idea, in place of every many-tab group shrinking.
2026-12-25. Built in the main checkout. Tests: `views/bottom_many_tabs.rs`, `live/live_tab_scroll.rs`.
