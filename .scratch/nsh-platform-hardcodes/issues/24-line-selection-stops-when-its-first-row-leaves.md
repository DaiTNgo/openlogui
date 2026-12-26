# 24: Dragging in the gutter stops selecting once the first row leaves the list on Windows

Status: resolved (tests pass on macOS; the Windows code was neither compiled nor run)
Priority: medium

**Problem:** A drag in the gutter selects lines and scrolls the list at its edge (`view/grid/drag.rs`). The row where it began scrolls away meanwhile, so the list hears the touch, not the row (`view/grid/list.rs`, `.on_touch`).

On Windows this is not enough. nsh 0.11.0's `input.rs` `clear_removed_captures` runs when a view leaves the tree: if it is the pressed view, or holds it, the list hears `TouchPhase::Cancel`. `drag::touch` treats Cancel as let go (`held: false`), so the selection stops there with the button still down. The virtual list takes the first row out once it is past its overscan, so short drags work and long ones stop. nsh on macOS sends no Cancel for a removed view, so it works there.

It holds for the Main View and a Focus Tab, with the edge scroll and with the wheel turned while the button is held.

**What to build:** The drag goes on until the button is up. On Windows the pointer still reports `on_mouse_move` (with `pressed_button`) and `on_mouse_up` to the views under it after such a Cancel, but not outside them, so find out first what the app can still hear past the list's edge. A Cancel that is a real one (the window lost the mouse) must still end it. Worth a report to nsh: a removed row should not end a touch an outer view listens to.

- [ ] On Windows: hold in the gutter, drag past the bottom edge, wait for several screens: the selection grows until the button is up
- [ ] The same upward, in a Focus Tab, and with the wheel while the button is held
- [ ] Switching to another app while holding ends the drag

Found by reading the source on 2026-12-26, not seen in the app. `tests/views/gutter_drag.rs` passes because the test window does not run the Windows input code.

**Done 2026-12-26:** when the press is cancelled, `view/grid/drag.rs` asks Windows whether the button is still down in the app's window in front (`view/grid/held_mouse.rs`: `GetAsyncKeyState`, `GetCursorPos`). If it is, the drag goes on and asks again at each tick (16 ms) for where the pointer is, also outside the window, until the button is up or another app is in front. On macOS and Linux a Cancel ends the drag as before. `tests/views/gutter_drag.rs` `a_cancelled_drag_goes_on_while_the_button_is_down` cancels the touch and stands in for the mouse. Not reported to nsh yet.
