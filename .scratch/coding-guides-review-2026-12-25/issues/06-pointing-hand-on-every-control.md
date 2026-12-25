# 06: The pointing hand is on every control

Status: done, in local main (`ccddda6d`, 2026-12-25); not looked at in the app

**Type:** task. **Blocked by:** none

Guide: leave the cursor alone on buttons, rows, tabs and menu items; the pointing hand is for links that open something outside the app.

`cursor_pointer()` or `Cursor::Pointer` is on 40 lines: the kit's controls, and 15 files outside `kit/`. `ui-behaviors/README.md` noted it on 2026-12-22 as a choice, and none was recorded.

**Recommendation:** follow the guide, as macOS and Windows apps do. Most of it is in `kit/` (`buttons.rs`, `controls.rs`, `rows.rs`, `segments.rs`, `chips.rs`, `cards.rs`, `fields.rs`, `overlay.rs`); features lose the call. Hover grounds stay, so a control still answers the pointer. If the hand is kept, write that in ADR-0047 so that reviews stop finding it.

## Done when

- [x] The choice is in ADR-0047.
- [x] If removed: `cursor_pointer` is left only on links to outside the app, and a guard in `tests/views/no_own_looks.rs` says so. Resize, grab and text cursors stay.

## Decision (2026-12-25)

Removed. By the owner's rule for open UX choices: Apple's HIG and the Windows guidelines both keep the arrow on controls and the hand for links. Record it in ADR-0047.

## Comments

2026-12-25: Commit 745a0908. No link to outside the app was found, so no hand is left. The guard's allowlist is empty.

2026-12-25, tested (6322d80e): Tests pass, the guard too.

2026-12-25: All 1208 tests of log_nsh passed on `c12053a0`; the merge itself, with what main got after that, was only compiled.
