# 12: Local constants snapped to steps, area: Devices, Commands, Settings, pickers

**What to build:** Same as 11 for `devices/*`, `commands/*`, `compare/*`, `settings.rs`, `plugins_ui.rs`, `font_ui.rs`, `picker_ui.rs`, `palette_ui.rs`, `theme_ui.rs`, `format_templates_ui.rs`, `log_format_ui.rs`, `hl_ui.rs`, `filter_hl.rs`, `patterns_tab.rs`, `otel_tab.rs`, `terminal.rs`, `follow_browser.rs`, `bookmarks.rs`, `marks.rs`, `diagnostics.rs`, `kit.rs` widgets (switch, checkbox, buttons).

**Blocked by:** 09, 10

**Status:** ready-for-agent

Rule (owner, 2026-12-20): no hard-coded values; the only literals left are negative offsets with `// token-ok: negative offset`. Use the `nsh-core` builders as they are; do not add constants. Research and counts: tickets 01 to 04. Parallel-agent rule: code and commit only, the owner runs tests.

- [ ] Same acceptance as 11 for these files
- [ ] `kit.rs` holds no length literal outside what `nsh-core` offers (switch thumb position, `checkbox`, `box_btn` use steps)
