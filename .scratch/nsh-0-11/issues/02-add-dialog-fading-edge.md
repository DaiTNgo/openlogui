# Add Device dialog: use `fading_edge_length`

Status: resolved

`faded_scroll` / `fade` in `src/devices/add_dialog.rs` draw two overlay views and track scroll offset, view height and content height in three signals. NSH 0.10 has `fading_edge_length` on a scroll view (`Scrollable` trait, `FadingEdge`).

## Done when
- The body fades at an edge only while there is more beyond it (20 px, `FADE_H`), as today.
- The overlay views and the signals only they need are gone; the calls into `Nav` (`viewport`, `scrolled`, `content`) stay.
- `tests/views/no_own_looks.rs` ceilings are lowered if they change.
- Compared by eye before and after: NSH fades the content itself, today's code paints the card's ground over it.

## Comments

2026-12-24: Code done, tests pass. Left: compare by eye; the fade now grows with what is hidden instead of switching on.

2026-12-24: Checked by the user in the app: OK.
