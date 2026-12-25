# 05: The strip moves only when it should, and × is under the pointer

Status: done
Type: bug
Blocked by: the fix of 2026-12-25 (no gap after a close, no second scroll) being committed

Found by the review of 2026-12-25, by reading the code; none was replayed in the app. Paths are in `crates/log_nsh/src/`.

1. **Medium. Opening the tab that is open already does not bring it into sight.** `TabStrip::drawn_anew` reveals only when what it draws changed. 13 lists, 20 open, wheel to the start, pick the ticked "Bookmarks 20" in "All tabs": nothing moves. The same for + on the open unused list, `bookmark.switch_list` and the shortcut. Spec: into sight "bằng bất cứ cách nào".
2. **Medium. With two columns, a press in the other column undoes a scroll by hand.** The box's buttons come and go with the part the user works in (`group_box`, `show_acts`), so the strip gets wider or narrower, and `viewed` → `InSight::strip_width` reveals the open tab.
3. **Medium. × on the wrong tab after the open list with Bookmarks is closed.** The list that takes the Bookmarks opens and is revealed 16 ms later; `all_tabs` has named the neighbour of the closed tab by then.
4. **Low. No × after a close near the end, not at it.** `slid_under` says `Between`; the pointer is on a tab all the same. It also uses the width from before "All tabs" goes.
5. **Low, suspected. A double click on a list cut off at the right can press its ×.** The first click reveals the tab, which slides left under the pointer; `Shield` is raised for folded groups only.

**What to build**

- 1: a request to open a tab reveals it, whether or not it was open.
- 2: a new width of the strip reveals the open tab only if it was whole in sight before; the row's own width goes on as now.
- 3 and 4: do not foresee which tab slides under the pointer. Keep the pointer's place from the press, and once the strip has settled (after a reveal, if any) look which tab is there. One rule in place of `Closing`, `Slid` and `slid_under`.
- 5: replay it first; if real, raise the shield when a press scrolls the strip.

- [x] A headless test for each of 1–4, failing first
- [x] 5 replayed: a test, or a line here saying why it cannot happen
- [x] `closed_tabs_leave_no_gap` and `tabs_close_one_after_another_with_the_pointer_at_rest` still pass

## Comments

2026-12-25: All five were real: the tests `the_strip_moves_only_to_show_a_tab_asked_for` (1, 2), `the_close_box_is_on_the_tab_under_the_pointer` (3, 4) and `a_double_click_on_a_cut_tab_does_not_close_it` (5) fail on the code before and pass now. The strip keeps the pointer's place while it is on the row, not from the press only.
