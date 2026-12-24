# 17: The Shell's right-click menu has no Copy or Paste

**Status:** built, not run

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

## Comments

**2026-12-24, built, not run.** Nothing was compiled or run (agents in parallel).

- **The menu** (`shell`, `devices/tab.rs`) is nsh-base's `context_menu` with the kit's menu rows, as Device Files has: arrow keys and Return work in it. Esc is bound by the tab while the menu is open, because the app's own Esc in `lib.rs` hears the key first.
- **Copy** takes what was selected as the menu opened. `on_text_selection_change` reports only from the outermost selectable view, so one was put around the Terminal, whose list selects by itself. That also fixes something the ticket did not know: by nsh-core's rule (`context_menu_target`), a right click on the text itself went to the system's edit menu, and the app's menu came only on empty ground.
- **Paste** encodes the clipboard's text as nsh's `encode_paste` does (a copy in `devices/paste.rs`, since that one is private) and goes through `send_text`, so the question of 16 comes too. Whether bracketed paste is on comes from the emulator: `kit::ansi::PasteMode`, given above the Terminal, picked up by `Lit::new` and set in `feed`.
- **Clear** asks the check of 15 first. Busy: nothing is sent, and only the lines above the screen go; what is on the screen stays, since redrawing it is the program's. Not known (ADB, no answer in a second): as today, `^L` is sent.
- **Shortcuts are not from the Keymap:** it leaves out editing keys on purpose, and Copy and Paste are no Commands. The menu shows the Terminal's own keys (⌘C / ⌘V, Ctrl+Shift+C / Ctrl+Shift+V) through `key_label`.

Tests, from `crates/log_nsh`:

- `../../scripts/agent-cargo.sh cargo nextest run --test devices_files device_shell_menu device_shell_input devices::`
- `../../scripts/agent-cargo.sh cargo nextest run --lib devices::paste kit::ansi`

To look at in the app, which no headless test shows: a right click on selected text on macOS opens this menu and keeps the selection.
