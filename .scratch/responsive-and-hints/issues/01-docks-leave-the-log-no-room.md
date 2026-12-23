# 01: The docks leave the log no room in a narrow window

**Type:** HITL. **Status:** needs-triage. **Blocked by:** the uncommitted splitter work in the main checkout (`Layout::docks_in`, `reuse-review/16`); land that first.

At 720 with both docks open, 187ef464 draws them at 250 and 320: 150 pt are left, which show the start of TIMESTAMP and no MESSAGE (`shots/log-view-720.png`).

`docks_in` (not committed yet, not measured here) shrinks the docks to keep `BETWEEN_DOCKS_W` 360 for the log, but stops at their least widths, 180 + 240. By that arithmetic 720 leaves 300, not 360, and below 780 the room is never reached.

**Proposal**
- Under 780 with both open, only one dock shows: opening one hides the other. The hidden one comes back when the window is wide again; what is saved does not change.
- Settings and the other pages do not show the left dock under 960 (they need the width, see 02).
- Start page: `PAGE_W` 560 becomes a maximum; at 720 it is 33 pt too wide for its room.

**Owner decides:** hide one dock (proposed), or let a dock float over the log.

- [ ] At 720, 780 and 960 with both docks asked for, the log has at least 360
- [ ] Widening the window restores both docks and their widths
- [ ] Start page has no overflow at 720
