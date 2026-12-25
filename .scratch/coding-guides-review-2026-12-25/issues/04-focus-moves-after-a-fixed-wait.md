# 04: Focus moves after a fixed wait

Status: done, in local main (`ccddda6d`, 2026-12-25); not looked at in the app

**Type:** task. **Blocked by:** none

Guide: move focus with a ref's `focus()` from an event or an effect that follows the state change.

## What happens

30 `set_timeout` calls exist to focus something, mostly after 30 ms (also 1 and 40 ms), because the field is not there yet when the state is set. The wait is a guess, and a miss is silent: `focus()` on a ref no element carries does nothing (`nsh-core-0.11.0/src/element/element_ref.rs`, `reach`). On a slow machine, such as the Cloud PC without a GPU, the field may come later than 30 ms: the keyboard stays where it was, and what is typed goes there. When the wait is long enough, keys typed in it still go to the old place.

No failure was seen. The app already uses `auto_focus(true)` in 23 places, with no timer.

The calls: `commands/tab.rs:499`, `:547`; `devices/delete_ask.rs:22`; `devices/ending.rs:263`; `devices/files/path.rs:190`, `:247`; `devices/name_dialog.rs:209`; `devices/paste.rs:142`; `devices/settings/test_foot.rs:317`; `devices/shell.rs:275`; `devices/tab.rs:182`; `focus/patterns/details.rs:81`; `focus/tabs.rs:1265`, `:1291`, `:1378`; `highlight/format_templates.rs:105`; `highlight/reorder.rs:50`; `kit/overlay.rs:52`; `kit/row_focus.rs:125`; `live/console/cmds.rs:87`; `live/console/panel.rs:347`; `live/console/save_row.rs:107`, `:235`; `live/terminal_panel.rs:113`, `:457`; `marks/reorder.rs:48`; `settings/actions.rs:119`; `shell/bottom_tabs.rs:32`; `spaces/ask.rs:234`; `view/nav.rs:217`.

## What to build

1. A field made by the change (a rename, a dialog's first field): `auto_focus(true)`, no timer.
2. A button or a row made again: one helper in `kit/` that focuses when the element is there (its first layout, or an effect the element's builder registers). Try it on `kit/overlay.rs` and `kit/row_focus.rs` first, as others go through them.
3. An element that is always there: `focus()` at once.

Read each call's comment first: some wait for another reason (a closing menu gives the focus back to its trigger).

## Done when

- [x] No `set_timeout` whose only work is a focus, but for those with a comment that says what else it waits for.
- [x] Tests for the helper: focus lands on an element made late, and not on one that never comes.
- [x] Run the tests of each feature touched.

## Comments

2026-12-25: Commit 0edec43c. `once_shown` and `focus_shown` in `kit/row_focus.rs`, on nsh's `after_answer`. Six timers stay, with a comment: `devices/files/path.rs` (two), `devices/shell.rs`, `live/terminal_panel.rs`, `focus/patterns/details.rs`, `settings/actions.rs`. `devices/settings/form.rs` (not in the list) is as it was. To look at in the app: questions opened from a native menu.

2026-12-25, tested (6322d80e): Tests pass. Still to look at in the app: questions opened from a native menu.

2026-12-25: All 1208 tests of log_nsh passed on `c12053a0`; the merge itself, with what main got after that, was only compiled.
