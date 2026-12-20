# 02: Remove unused `crate::tokens` imports

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

34 files import `crate::tokens` and no longer use it (left by tailwind-builders 15/18), plus `self` in `commands/tab.rs:25` and
`nsh_core::keymap::When` in `devices/settings.rs:20`. Remove them. Mechanical, one commit.

- [ ] The compiler reports no `unused import` in log_nsh
