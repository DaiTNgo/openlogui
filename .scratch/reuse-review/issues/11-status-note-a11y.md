# 11: Status-bar note: kit buttons, read aloud

**Type:** AFK. **Status:** resolved (on branch, not built or tested). **Blocked by:** None.

One note at a time: state.rs:1265 `toast_for` (6 s) + status_bar.rs:220-258 `toast_view`. Its Undo/action buttons are raw `pressable()`, not kit buttons; screen readers hear nothing. `ToastStack` does not fit (floating stack; ours lives in the status bar) — named gap. Reusable: `ToastManager` (toast/manager.rs:104: timeout, pause on hover) and the `toast()` root's announcement (toast/root.rs:63).

- [x] Undo/action are kit buttons (`kit::note_btn`, nsh-base `Button` inside the old `pressable` box)
- [x] The note is a `status` role, polite live region; hover and focus pause the timeout (the same rule, not `ToastManager`; see Comments)
- [x] Gap written next to `toast_view`

## Decision (2026-12-20, owner: follow the widely adopted standard)

The note is a polite live region (WAI-ARIA `status` role, announced without moving focus). Hover and focus pause the timeout (WCAG 2.2.1 Timing Adjustable; WCAG 2.2.2 for auto-hiding content); an Undo/action note stays until dismissed or at least the 6 s after the pointer leaves. Gap for `ToastStack` stays as written.

## Comments

- Code: `status_bar.rs` `toast_view`, `kit.rs` `note_btn`, `state.rs` `toast_for` / `toast_arm` / `toast_hold` / `toast_unheld`.
- Rule built: hover (mouse enter/leave on the note) or focus (on/blur of its buttons) holds the note; arming a timer bumps a counter so a held or replaced note's old timer does nothing; after both leave, 6 s more. Applies to plain notes too.
- `ToastManager` not used: it needs a 50 ms interval and a list; the note is one signal. `ToastStack` stays a gap (floating stack), written at `toast_view`.
- Not built or tested. Open for the test pass: (a) a screen reader (or `inspect`) says the note on first mount (a live region mounted with its text may not be read; if not, add `announce_for_accessibility` in `toast_for`); (b) hover holds, leave gives 6 s more; (c) Tab reaches Undo, Enter presses it; (d) screenshot: look unchanged (button now has `gap_1p5` inside the button, not the old pressable); (e) `on_mouse_enter(move || ..)` / `LiveRegion` import compile.
