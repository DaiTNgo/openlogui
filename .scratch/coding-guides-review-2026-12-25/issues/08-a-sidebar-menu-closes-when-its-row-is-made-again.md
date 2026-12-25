# 08: A sidebar menu closes when its row is made again

Status: done, in local main (`ccddda6d`, 2026-12-25); not looked at in the app

**Type:** bug. **Blocked by:** none

Found while testing 07. The code is older than this review.

## What happens

Right click a Log Space or a file in the sidebar. If the sidebar is drawn again while the menu is up, the menu closes with nothing chosen. The sidebar draws every row again when anything it shows changes (`tree_of`, `shell/left_dock.rs`): a read ends and a file's "does not match the Log Format" mark changes, another file is shown, or the state of a Live Log Space changes.

Why: nsh closes a menu when the owner that opened it goes, and the owner was the row.

It came out because 04 took away a 30 ms wait before the focus moves. With the wait, `source_file_set_format` opened its menu 28 ms after the last redraw; without it, 5 ms before. That test passed 8 of 8 runs on main and 4 of 8 on the branch.

## What was built

`popup_actions` (`shell/space_menu.rs`) opens the menu under no owner, so it stays open when the rows are made again.

## Done when

- [x] A headless test makes the rows again while a row's menu is up, and the menu stays open (`tests/devices_files/source_file_set_format.rs`): 4 of 4 runs pass with the fix, 0 of 4 without it.
- [x] Every test passes with main merged in (`c12053a0`).
- [ ] Looked at in the app: a menu held open on a Live Log Space while its state changes.

## Not covered

The other menus: see 09.

## Comments

2026-12-25: All 1208 tests of log_nsh passed on `c12053a0`; the merge itself, with what main got after that, was only compiled.
