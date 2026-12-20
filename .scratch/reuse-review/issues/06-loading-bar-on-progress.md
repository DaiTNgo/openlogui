# 06: Loading bar on `Progress`

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

tab_bar.rs:100-121 and view_bar.rs:333-355 are the same loading bar (track + `w(percentage(fill))`, clamp 6 vs 8), no progressbar role. `nsh_base::Progress` (progress.rs:14: `value` 0–100, `track_class`, `indicator_class`, `accessibility_label`).

- [ ] One `kit::loading_bar(pct)` on `Progress`; both sites use it; test ids kept
