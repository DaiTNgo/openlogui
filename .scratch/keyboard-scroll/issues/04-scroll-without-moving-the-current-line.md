# 04: Scroll without moving the current line

Status: needs-triage

**Blocked by:** 01.

## Idea

VS Code's `scrollLineUp/Down` and `scrollPageUp/Down`: the view moves, the current line (and the Inspector) stays. Proposed for later: few people use it, and the wheel already does this.

VS Code's keys: macOS ⌃PageUp/Down (line), ⌘PageUp/Down (page); Windows and Linux Ctrl+↑↓ (line), Alt+PageUp/Down (page).

To decide before building: off macOS, Ctrl+PageUp/Down is Previous / Next Tab here (ADR 0053); VS Code's line keys there are Ctrl+↑↓, which do not clash.
