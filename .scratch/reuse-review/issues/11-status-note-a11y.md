# 11: Status-bar note: kit buttons, read aloud

**Type:** AFK. **Status:** ready-for-agent. **Blocked by:** None.

One note at a time: state.rs:1265 `toast_for` (6 s) + status_bar.rs:220-258 `toast_view`. Its Undo/action buttons are raw `pressable()`, not kit buttons; screen readers hear nothing. `ToastStack` does not fit (floating stack; ours lives in the status bar) — named gap. Reusable: `ToastManager` (toast/manager.rs:104: timeout, pause on hover) and the `toast()` root's announcement (toast/root.rs:63).

- [ ] Undo/action are kit buttons
- [ ] The note is announced; hover pauses the timeout (ToastManager or the same rule)
- [ ] Gap written next to `toast_view`

## Decision (2026-12-20, owner: follow the widely adopted standard)

The note is a polite live region (WAI-ARIA `status` role, announced without moving focus). Hover and focus pause the timeout (WCAG 2.2.1 Timing Adjustable; WCAG 2.2.2 for auto-hiding content); an Undo/action note stays until dismissed or at least the 6 s after the pointer leaves. Gap for `ToastStack` stays as written.
