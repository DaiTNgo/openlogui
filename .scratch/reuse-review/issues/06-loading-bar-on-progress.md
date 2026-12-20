# 06: Loading bar on `Progress`

**Type:** AFK. **Status:** resolved (on branch, not built or tested). **Blocked by:** None.

tab_bar.rs:100-121 and view_bar.rs:333-355 are the same loading bar (track + `w(percentage(fill))`, clamp 6 vs 8), no progressbar role. `nsh_base::Progress` (progress.rs:14: `value` 0–100, `track_class`, `indicator_class`, `accessibility_label`).

- [x] One `kit::loading_bar(id, pct, min, inset, label)` on `Progress`; both sites use it; track test ids kept (`loading-bar`, `search-loading`/`fp-find-loading`)

## Comments

- Not built or tested. To check: bar looks the same in the tab bar (edge to edge, clamp 6) and the search field (inset, rounded, clamp 8); an absolute wrapper adds no flex gap; `tests/views/loading_bars.rs`.
- Gap: `Progress` has no test id for the indicator, so `loading-bar-fill` is gone (no test used it). The indicator's width is `value%` of the track by nsh, same as before.
- The track/indicator styles are passed as `track_style`/`indicator_style` (kit look, tokens via `theme()`); the progressbar role and label "Loading" are new.
