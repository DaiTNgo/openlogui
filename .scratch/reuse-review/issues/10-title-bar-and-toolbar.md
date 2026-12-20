# 10: Title bar on `TitleBar`; Toolbar role

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

- title.rs:44-58 pads by hand from `title_bar().left/right` + `.window_drag(true)`. `nsh_base::TitleBar` (title_bar.rs:66) also gives the min height of the system area and the move when traffic lights appear in full screen. Our extra padding goes on an inner view. AFK part.
- `Toolbar` (toolbar.rs:16) for view_bar.rs:448 and status_bar.rs:36 gives roving focus and the toolbar role, but **changes Tab order** (one Tab stop per bar, arrows inside). Owner decides.

- [ ] TitleBar adopted, same look on macOS (full screen too) and Windows
- [ ] Toolbar: decision recorded

## Decision (2026-12-20, owner: follow the widely adopted standard)

Adopt `Toolbar` for the View Bar and the status-bar dock buttons: the WAI-ARIA toolbar pattern is one Tab stop per toolbar, arrow keys move inside, Home/End to the ends. Fields inside a toolbar (Find, Go to time) keep their own text keys; Left/Right stay in the field while it has focus (WAI-ARIA note on toolbars with text inputs). TitleBar as written above.

Type is now AFK.
