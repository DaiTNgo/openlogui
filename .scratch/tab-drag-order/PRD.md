# Review: dragging the tabs of the tab bar

Status: needs-triage
Found: 2026-12-25, a review (SOLID, KISS, patterns, and behavior against the request) of the uncommitted change that lets every tab of the user's be dragged (`shell/tab_order.rs`, `shell/tab_bar.rs`, `ws/ids.rs`). Read and traced in the code; nothing was run for it.

## Verdict

The core holds: `arrange` and `moved` are pure and tested, one `drop_place` serves the tabs and the empty bar, `rename_page` replaced two copies, the drawn order and the keyboard order come from one function.

The weak spot is the state: the order is a second list (`Ws::tab_order`) beside `Ws::tabs` and `Ws::pages`, and it is only brought up to date by a drag and a rename. The bugs of ticket 01 all come from that. Fix 01 before the change is committed.

## Tickets

- 01 the kept order follows the tabs (bug; do first)
- 02 an agent the window follows ends a drag (bug)
- 03 dragging in a file of its own, copies removed (cleanup, no change of behavior)
- 04 the order of pages after a restart (a decision)

## Looked at and left alone

- `Kind::{User, Agent}`: two real cases, clearer than the `Option` before.
- Separate `dynamic`s for the user's tabs, the Agent Groups and the notes: needed, a drag ends when its source is drawn again.
- No trait or generic reorder component: Bookmarks, Highlight Rules and the Bottom View weigh drops by other rules. One user would make it speculative.
- `TabRef::pinned` is ignored by a drag, as before; nothing in the app sets it.
- The user's pages now come before the Agent Groups, in the bar and for ⌘1–9 and ⌃Tab. It follows from one row for the user's tabs.
