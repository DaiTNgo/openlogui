# 10: Title bar on `TitleBar`; Toolbar role

**Type:** AFK. **Status:** resolved (on branch, not built or tested). **Blocked by:** None.

- title.rs:44-58 pads by hand from `title_bar().left/right` + `.window_drag(true)`. `nsh_base::TitleBar` (title_bar.rs:66) also gives the min height of the system area and the move when traffic lights appear in full screen. Our extra padding goes on an inner view. AFK part.
- `Toolbar` (toolbar.rs:16) for view_bar.rs:448 and status_bar.rs:36 gives roving focus and the toolbar role, but **changes Tab order** (one Tab stop per bar, arrows inside). Owner decides.

- [x] TitleBar adopted (code; look on macOS full screen and Windows still to be checked by screenshot)
- [x] Toolbar: decision recorded (adopted, see Decision) and applied to the View Bar and the status bar

## Decision (2026-12-20, owner: follow the widely adopted standard)

Adopt `Toolbar` for the View Bar and the status-bar dock buttons: the WAI-ARIA toolbar pattern is one Tab stop per toolbar, arrow keys move inside, Home/End to the ends. Fields inside a toolbar (Find, Go to time) keep their own text keys; Left/Right stay in the field while it has focus (WAI-ARIA note on toolbars with text inputs). TitleBar as written above.

Type is now AFK.

## Comments

- Code only, not built or tested. `title.rs`: `nsh_base::title_bar()` replaces the hand padding; our `XL`/`MD` padding is on an inner row (`flex_1`, `window_drag`). The old `nsh_core::...::title_bar()` insets import is gone. Check: traffic lights in full screen move the content, Windows caption buttons keep clear, same height (`TITLE_BAR_H`) and look.
- `view_bar.rs`: `toolbar()` with label "View Bar". Its `Button`s (live Pause/Clear, Sources...) are the roving items. Gap: chips built from `pressable()` views (Scope chip, "Drop them now", history buttons) are not nsh-base `Button`s, so they are not toolbar items and stay Tab stops of their own; they need their own ticket (move to `button()`). Search / Go to time keep their text keys.
- `status_bar.rs`: new `kit::small_toolbar` (same look as `small_bar`), `bar()` is a "Status Bar" toolbar; `docks_bar` and `log_status_bar` return `ToolbarElement`, and the `dynamic` branches use `.into_element()`. Same gap for the `row_btn()` chips (error/warn counts, Log Format) that are plain pressables.
- To test: Tab goes to the bar once, arrows/Home/End move inside; Tab order change is expected (decision). `no_literals` green; screenshots before/after (no layout shift). Compile risks: `ToolbarElement` style methods (`h`, `bg`, `border_t`) and `ComponentBuilder` import.
