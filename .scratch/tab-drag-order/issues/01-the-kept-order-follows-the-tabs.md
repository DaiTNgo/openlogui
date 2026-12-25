# 01: The kept order follows the tabs

Status: done
Type: bug
Blocked by: None

**Problem:** `Ws::tab_order` changes only on a drag and on `rename_page`. `arrange` (`shell/tab_order.rs`) hides keys whose tab is gone but never removes them, and nobody renumbers File Views. After a first drag:

| State | Now | Should be |
|---|---|---|
| Order 2, 1, 3; close 1, open it again | 2, 1, 3 (`Ws::tabs` says 2, 3, 1, and so does a restart) | 2, 3, 1 |
| Then open Log Space 4 | 2, 1, **4**, 3 | 4 after the last Log Space tab |
| A page closed and opened again | its old place | the end, as `arrange`'s doc says |
| File Views S:1, Settings, S:2; file 0 of S is removed (`file_removed`, `spaces/actions.rs:172`, renumbers `Ws::tabs` only) | S:0, S:1, Settings | S:0, Settings, S:1 |

As the bar and `Ws::tabs` then disagree, closing the shown tab (`close_tab`, `view/tabs.rs`) shows a tab that is not its neighbor in the bar. With a page between two Log Space tabs it skips the page too: decide whether that is wanted.

It also breaks ADR 0048: R3 (one writer per signal: `move_tab` and `rename_page` both write it, and `move_tab` sets `Ws::pages` from `shell/`) and R13 (a new bare signal in `Ws`, not in the list).

**What to build** (one owner of the order, no new abstraction):

- `ws/` holds the only writers of `tab_order`: set the order, rename a page, shift the parts of a Log Space's files. `move_tab` and `file_removed` call them.
- A closed tab leaves the order when it closes. One effect on `tabs` and `pages` that keeps `arrange(..)` as the order does it for every way a tab closes; write only when it differs. Until the first drag the order stays empty.
- Say in `move_tab` why `Ws::pages` is sorted too (the MCP `get_state` list), or drop it.
- Add `tab_order` (and `pages`, `page`, missing today) to R13's list of shared navigation state.

**Watch out:** Undo of Remove Log Space puts its tabs back by their place in `Ws::tabs`. Once closed keys are dropped, a page beside them may end up on their other side. Accepted, unless triage says otherwise.

- [x] Unit tests: each row of the table
- [x] Headless (`tests/views/tab_drag_order.rs`): drag, close, open again; the bar's order is that of `Ws::tabs`
- [x] Headless: ⌃Tab goes in the drawn order after a drag

## Comments

2026-12-25, done. `tab_order::install` keeps the order to the tabs that are open once one was dragged; `set_tab_order`, `rename_page` and `tab_order_without_file` (`ws/ids.rs`) are its only writers, each in one `batch` with the change of the tabs it goes with. `Ws::pages` is still sorted, for `get_state`. The headless tests fail without the fix. Not changed: closing the shown Log Space tab still shows the next Log Space tab, past a page between them.
