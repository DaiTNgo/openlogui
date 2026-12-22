# 19: Split button

**Type:** AFK. **Status:** done 2026-12-22. From the look at what ticket 09 left, 2026-12-22.

An action with a ▾ of its other ways, drawn twice and not alike: "Add Device ▾" is one box with a line in it (`shell/left_dock.rs`), "Load more ▾"
is two buttons with a gap (`live/ui.rs`). Fluent `SplitButton`: a primary action button and a menu button in one box.

Blocked by: 18 (same file).

- [x] `split_btn(btn, menu_name, menu_id)`: takes a `Btn`, so appearance, tone, size and disabled are the button's. Two Tab stops; the ▾ says "has popup" and expanded
- [x] Both callers. "Open Files…" (no ▾) stands in the same box, so nothing moves when the dock changes: a `Btn` of the same look

## As built

`split_btn(action, name, id).on_press(press, |more| ..)`: the caller ends the ▾, with a press or as the trigger of a `Menu`. Open Files and Add Device are centered in the box now.
