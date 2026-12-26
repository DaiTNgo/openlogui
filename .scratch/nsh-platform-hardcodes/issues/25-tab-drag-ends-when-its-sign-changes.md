# 25: Dragging a tab by its sign ends when the sign changes on Windows

Status: resolved (tests pass on macOS; not run on Windows)
Priority: low

**Problem:** `shell/tab_bar.rs` `sign_slot` draws the sign of a tab again whenever it changes: a tab on Watch counts new ERRORs, so in a flood that is often. On Windows, if the drag began on the sign itself, the view pressed is taken out, nsh 0.11.0 (`input.rs` `clear_removed_captures`) sends `TouchPhase::Cancel`, and nsh-core ends the drag: the tab stays where it was. Same cause as ticket 24. Begun on the tab's name it is not affected. A click still works: the press belongs to the tab.

**What to build:** The sign takes no press of its own, so the tab is what is pressed. `pointer_events(None)` on the slot would do it but also takes its tooltip away: keep the tooltip (on the tab, or on a view that stays while only what is inside it changes and takes no pointer).

- [ ] On Windows: hold the sign of a tab on Watch while ERRORs come in, drag it: the drag goes on
- [ ] The sign's tooltip still shows

Found by reading the source on 2026-12-26, not seen in the app.

**Done 2026-12-26:** the slot of the sign stays and takes the pointer; what is drawn in it takes none. The tooltip is the slot's and its text follows the sign (off while there is no sign). `tests/views/tab_signs.rs` checks the tooltip; the drag itself only Windows can show.
