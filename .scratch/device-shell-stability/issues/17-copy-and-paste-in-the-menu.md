# 17: The Shell's right-click menu has no Copy or Paste

**Status:** ready-for-agent

**Blocked by:** 16 (Paste goes through its question)

## What happens

The menu (`shell`, `log_nsh/src/devices/tab.rs`) has Copy all, Clear and New Shell. Selected text can be copied only with the keyboard, and nothing can be pasted with the mouse. **Clear** also sends `^L` to whatever runs (`clear_shell`), so `vim` or a program reading input gets a key nobody pressed.

## What to build

Menu, in this order: **Copy**, **Paste**, **Copy all**, then **Clear**, **New Shell**.

- **Copy:** the selected text; disabled with no selection. The right click must not lose the selection. `on_text_selection_change` on a view around the rows gives the text elsewhere in the app (`live/console/panel.rs`); check that it does for `Terminal` too.
- **Paste:** the clipboard's text, exactly as ⌘V / Ctrl+Shift+V sends it: line breaks, bracketed paste, markers in the text removed, and the question of 16. Disabled when the clipboard has no text or there is no Shell. `TerminalApi` has no paste and does not tell the modes; the app's own emulator wrapper (`kit::ansi::Lit`) sees them, so it can say whether bracketed paste is on. Do not guess.
- **Clear:** `^L` goes only when the Shell is at its prompt, by the check of 15. If 15 is not in yet, or it cannot be known, keep today's behavior and write that here.
- Shortcuts shown beside the items come from the Keymap and follow each OS.
- The app's shared menu parts are used if they fit; the menu closes on Esc.

## Done when

- [ ] Select, right-click, Copy: the clipboard holds that text, with its line breaks.
- [ ] Paste sends the same bytes as the shortcut, with bracketed paste on and off.
- [ ] Copy and Paste are disabled as said above.
- [ ] Clear while a program runs sends it nothing (once 15 is in).
