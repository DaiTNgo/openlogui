# 07: The rules of the Bookmarks lists leave the screens

Status: done
Type: refactor
Blocked by: the fix of 2026-12-25 being committed

Breaches of ADR-0048 this work added to (some of it was there before):

- **`shell/bottom_view.rs`, `all_menu` (Medium).** L4 holds no "logic of a feature": it counts the Bookmarks of each list, picks the live Find over the kept one and cuts it. `marks` and `focus::tabs` each give their rows (name, detail, ticked); shell keeps the menu and what a pick does.
- **`marks/bookmarks.rs` writes the area's signals (Medium).** `actions.rs` is "the only writer". `new_list`, `close_list(s)`, `close_other_lists`, `close_unused_lists`, `put_lists_back` and the renaming go there.
- **Rules that need no `Ws` (Medium, R3/R8).** `unused(lists, used)`, `to_tidy` and "which list opens next" become pure functions in `marks/model.rs` with unit tests.
- **Worked out twice (Low).** `view/cmds.rs`: `close_other_lists` asks `others_of`, then the action asks it again; `close_list` finds `to` and `moved` itself. The action returns `{ closed, moved, to }`; `others_of` is private.

- [x] No `.set(`/`.update(` of a `marks` signal left in `bookmarks.rs` outside the load of `bottom_tabs.tsv` and tests
- [x] Unit tests for the three rules; `scripts/check_layout.sh` ok

## Comments

2026-12-25: `marks/bookmarks.rs` still sets `card_drag` and `moved_ref`: the state of a drag on screen, not a list or a Bookmark; it was there before.
