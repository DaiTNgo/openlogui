# Keymap page on `ShortcutInput`

Status: wontfix

The page records keys itself (`src/settings/keymap_page.rs`, `record` in `src/settings/actions.rs`). NSH 0.11's `ShortcutInput` captures all keys and suspends the keymap while focused.

## Differences to decide before adopting
- Backspace/Delete clears instead of being recorded; Tab moves focus.
- It reports NSH keystroke strings (`ctrl+shift+t`); the app keeps `log_core::keymap::Shortcut`.
- The app's conflict note ("moved from ...") must stay.

Start with a short trial; keep the current code if it cannot keep these behaviors.

## Comments

2026-12-24: Not adopted: bare Delete could no longer be bound, and the Fixed Key notes for Backspace, Tab and Shift+Tab would be lost. See ticket 09.
