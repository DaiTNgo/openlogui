# 01: One frame for every status bar

**Status:** ready-for-agent

**Blocked by:** none

**What to build:** A shared builder `[docks] │ [left, shrinks] ── spacer ── [right, kept]` used by the Log Space bar (`shell/status_bar.rs`), the Device bar (`devices/tab.rs` `status_bar`) and the dock-only bars (Settings, Log Format, Command, Compare, start page). The three dock buttons and the bar box (`small_toolbar`, `statusbar` test ids) are defined once.
- [ ] The Device bar no longer builds its own box and dock buttons
- [ ] Existing test ids (`statusbar`, `statusbar-device`, `dock-*`) still resolve
- [ ] Left region has `min_w(0)`, `overflow_hidden`; right region is `flex_none`

## Comments
