# 02: The same keys in a Focus Tab

Status: ready-for-human

**Blocked by:** 01.

## Do

When a Focus Tab's list has the keys (`Fp::keys_here`), the keys of 01 move through the lines that tab lists. Each step does what a click on a line there does (`ListKind::press`): the Main View goes to the line too. When the keys are not there, 01 applies to the Main View.

The Focus Window keeps its own fixed keys: check which of these it already takes before binding.

## Done when

A test: press a line in a Focus Tab, ↓ takes the next listed line (not the next line of the file) and the Main View shows it; press a line in the Main View, ↓ moves there.

## Comments

2026-12-25, branch `claude/keyboard-scroll-02` (on 01's commit). Written, **nothing compiled or run** (parallel agents: code only). Only `scripts/check_layout.sh` ran (ok).

Written:
- `view/move_keys.rs`: `move_line` goes through the Focus Tab's lines while `Fp::keys_here` and the tab is in sight, else the Main View. The Page and First/Last Commands of the palette go the same way.
- `Fp::view_rows`: the Focus Tab's list now says which rows are in sight (`view/grid/list.rs`).
- Focus Window: it took none of these keys, except ↑↓ in its Find field (bound app-wide by `search::install`, kept). `focus_window_keys` binds them all there (`shell/bottom_view.rs`).
- Tests, unrun: one unit test in `move_keys.rs`, two in `tests/views/move_keys.rs` (main window, Focus Window).
- Fixed in 01's test (found by reading): `msg-N` counts from 1, so ↓ after `id:msg-60` is line 61, not 62. No compile error found in 01's code by reading.
- `CONTEXT.md`, Keymap paragraph.

Choices:
- From a current line the tab does not list, ↓ / PageDown count from the listed line before it, ↑ / PageUp from the one after.
- With the Bottom View hidden or the Focus group not on show, the keys go to the Main View.
- Last Line keeps the tab at its end as Live lines come. It does not turn the Main View's Follow on.
- ↑ with the tab's last row still in sight keeps following there, as a click does (no `leave_end` for Focus Tabs).
- At an end of the list the key only brings the Main View back to the line (no second press).

Not sure of: the Focus Window test (where the headless harness sends keys once a second window is open, and whether `fp-msg-11` is found there); how soon the list reports its rows while a key is held. Not tried in the real window.

Tests run 2026-12-25: `views` move_keys 3/3 and `live` live_trim pass, log_nsh lib and focus/follow/palette/keymap tests 724/725 (the one failure, the unlisted `Circle` icon, is not from this change and is fixed on main by 5d7b6242), log_core keymap 9/9. Fixed in the tests: a Focus Tab opens at its end, so they press lines it shows there; the Ctrl+Home/End test is built off macOS only (Keymap defaults follow the build system, so it has not run). Not tried in the real window.
