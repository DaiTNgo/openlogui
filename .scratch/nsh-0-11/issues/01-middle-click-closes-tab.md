# Middle click closes a tab

Status: resolved

`on_aux_click` (NSH 0.10) reports the middle button. No middle-click handling was found in `crates/log_nsh/src`. VS Code and browsers close a tab this way.

## Where
- Main tab bar, `src/shell/tab_bar.rs` (tabs and Agent Group tabs; close is `crate::view::tabs::close_tab`).
- Bottom View tabs that have a close box, `src/shell/bottom_view.rs`.

## Done when
- Middle click on a closable tab closes it, the same way its close box does; other tabs ignore it.
- Only the middle button: check `AuxClickEvent.button`, not back/forward.
- A headless test covers one main tab and one tab that cannot close (check how `nsh-testing` presses the middle button).

## Comments

2026-12-24: Done; headless test passes. Not tried with a real mouse. While a Bookmarks list is renamed, a middle click on the name field also closes the list.
