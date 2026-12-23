# 01: The docks leave the log no room in a narrow window

**Type:** HITL. **Status:** resolved. **Blocked by:** the uncommitted splitter work in the main checkout (`Layout::docks_in`, `reuse-review/16`); land that first.

At 720 with both docks open, 187ef464 draws them at 250 and 320: 150 pt are left, which show the start of TIMESTAMP and no MESSAGE (`shots/log-view-720.png`).

`docks_in` (not committed yet, not measured here) shrinks the docks to keep `BETWEEN_DOCKS_W` 360 for the log, but stops at their least widths, 180 + 240. By that arithmetic 720 leaves 300, not 360, and below 780 the room is never reached.

**Proposal**
- Under 780 with both open, only one dock shows: opening one hides the other. The hidden one comes back when the window is wide again; what is saved does not change.
- Settings and the other pages do not show the left dock under 960 (they need the width, see 02).
- Start page: `PAGE_W` 560 becomes a maximum; at 720 it is 33 pt too wide for its room.

**Owner decides:** hide one dock (proposed), or let a dock float over the log.

- [x] At 720, 780 and 960 with both docks asked for, the log has at least 360
- [x] Widening the window restores both docks and their widths
- [x] Start page has no overflow at 720

## Decision
In a window too narrow for both docks and 360 pt of log (under 780: 180 + 240 + 360), only one dock shows, the one opened last. Nothing floats over the log. What the user asked for stays as it is and comes back when the window is wide again. The toggle buttons, shortcuts and command checkmarks say what is on screen; the toggle of a hidden dock shows it and hides the other. At the start the left dock is the one that shows.

## Comments
2026-12-23: `bottom::on_screen` is the rule, the signals are `Ws::dock_front` and `Ws::dock_hidden`, so `filter` and `devices` need no import of `bottom`. `w.side` and `w.left` now notify on every write, so asking again for a hidden dock brings it up without each caller knowing. Start page: `PAGE_W` is a maximum. Tests: two unit tests in `bottom/layout.rs`, one GUI test in `tests/views/splitters.rs`; none run (no cargo in this session).
Not done: the proposal's "Settings and other pages do not show the left dock under 960" (Settings has its own narrow layout, ticket 02).

2026-12-23, after the merge (`claude/resp-integration`): compiled, tests pass, seen in the app at 720 and 960. Still so: at 960 with both docks the log has 390 pt, which ends before MESSAGE.
