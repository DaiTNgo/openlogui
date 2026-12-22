# 01: The Log Terminal panel floats, with Stop, Hide and Close

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

Decided 2026-12-22 (ADR-0039, amendment 2026-12-22; CONTEXT.md **Log Terminal**). Code: `crates/log_nsh/src/live/terminal_panel.rs` (panel fixed at `NORMAL_W` 640, `collapse`, `Phase::Stopped`, `stop_button`), `live/terminal.rs`.

- [ ] Title bar that drags the panel; a corner that resizes it (minimum size); clamp to the window; opaque (no alpha).
- [ ] Remember position and size across runs; first position top right under the top bar. Maximized keeps the free size apart and restores it; a double click on the title bar toggles it.
- [ ] Title bar buttons in the order Stop · Hide · Close, with tooltips and accessible names. Stop only while a command runs (same as the status row's Stop, ⌃C, kill after 2 s). Hide = today's `collapse` (⌃` unchanged).
- [ ] Close: ends the shell and its command, panel collapses, phase `Stopped` ("Shell stopped · Enter to start"); one confirm only while a command runs; lines and Breaks stay ("stopped · exit 130" as Stop does); opening again never starts a shell by itself.
- [ ] Terminal button on the top bar: lit dot while hidden and the shell lives, dimmed dot after Close, existing tokens; blink on input unchanged.
- [ ] Command Palette "Close Log Terminal" (`log_only`, like `log_terminal.toggle`); no default shortcut; Keymap can bind it. MCP: still no way for an agent to type into or close it (ADR-0039); list the Command in the allow-list of ticket `mcp-parity/16` with that reason.
- [ ] Esc still returns the focus to the log; it does not close the panel.
- [ ] Tests (related only, `cargo test --test terminal_commands`): Close ends the shell and keeps lines; Close with a running command asks; Hide keeps the shell; clamp and restore of the stored rectangle.

Out of scope: a window of its own for the panel; snapping to edges.
