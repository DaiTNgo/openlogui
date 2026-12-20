# 01: Remove dead code

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

Delete: `colors::hover_overlay`, `ansi::parse`, `live/android::saved_of`, `live/logcat_advanced_ui::{tag_grey_of,tag_grey,logcat_of}`,
`live/terminal::COMMANDS` (check the test that reads it first: its doc says a test fails on a missing id), `ruler::{y_of,snap_marker,lens_target}`,
`log_core::adb::appset` unused `new`, the unused variable at `live/terminal_ui.rs:287`. Then the `allow(dead_code)` ones with zero
callers (`kit::pill_badge`, `kit::soft_toggle_box`, `kit::text_btn_state`, `warm::is_warm`, `live::clock_state`) and drop their `allow`.
For the ones with one caller, delete the `allow` and let the compiler decide.

- [ ] The compiler reports no `never used` in log_nsh and log_core
- [ ] `grep "allow(dead_code)"` count drops from 38; each left has a reason in a comment
- [ ] No test lost: if a test is the only caller, the item is test-only (`#[cfg(test)]`)
