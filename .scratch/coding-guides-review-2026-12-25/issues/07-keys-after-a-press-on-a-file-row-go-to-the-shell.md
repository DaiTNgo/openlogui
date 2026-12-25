# 07: Keys after a press on a file row go to the Shell

Status: done, in local main (`ccddda6d`, 2026-12-25); not looked at in the app

**Type:** bug. **Blocked by:** none

Found while testing 03, and there before it: the same test on 2ebb008e does the same.

## What happens

On macOS, once a Device is connected its Shell has the keyboard. A press on a row of Device Files selects the row, and `list_on` says that the list has the keys, but the Terminal keeps the keyboard focus: nsh leaves the focus where it is on a press there (`press_leaves_focus`, nsh-core `core/focus.rs`), and a row is `.focusable(false)`. The list's keys are bound `When::NotEditing` (`devices/files/panel.rs`, `list_keys`), so with the Terminal focused they never run and what is typed goes to the Device's shell. Seen: a press on `d000`, then `f`: the prompt shows `deploy@prod-2:~$ f` and the selection stays. In the same way F2 reached the shell.

Once a field had the focus (the Filter opened and closed) the keys work, which is why the older tests pass.

Seen in headless tests only: look at it in the app on macOS, and on Windows, where a press does move the focus.

## What to build

A press on a row, or on the list's empty space, takes the keyboard from the Shell, so that ↓, F2, Delete, Enter and type-ahead act on the list. A press in the Shell gives it back.

## Done when

- [x] A headless test, macOS and Windows: connect, press a row, press ↓, F2 and a letter: the list acts and the Shell gets nothing.
- [x] A press in the Shell, then typing, goes to the Shell.
- [x] `open` in `tests/devices_files/device_files_many.rs` no longer opens and closes the Filter first.

## Comments

2026-12-25: All 1208 tests of log_nsh passed on `c12053a0`; the merge itself, with what main got after that, was only compiled. Fixed in `54fe96de`: a press on the list calls `dismiss_keyboard()`, and a box around a field in the list keeps its presses (`kit`, `keeps_presses`). Tests: `tests/devices_files/device_files_keys.rs`.
