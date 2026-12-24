# 12: Accents sent as separate characters are lost on the screen

**Status:** ready-for-agent

**Blocked by:** None (can start immediately)

## What happens

`tiếng` sent in decomposed form (`e` + U+0302 + U+0301, common in file names made on macOS) shows as `tieng` in the Device Shell. Text in composed form, as input methods usually type it, is right.

nsh-base 0.11's emulator returns from `print` (`term/vt.rs`) for every character of width 0, and its `Cell` holds one `char`. Copy takes the text from the same cells, so the accents should be missing there too, and a file name copied from the screen would then not be found. Any other terminal built on this emulator, such as the Log Terminal's screen, has the same fault.

Found by reading the code on 2026-12-24; not reproduced yet.

## What to build

A character of width 0 joins the one before it, on the screen and in what is copied, with no change of column.

**Trial first (decided 2026-12-24 by the user):** `alacritty_terminal` as the engine, behind `TerminalEmulatorFactory`. It keeps combining characters in each cell and knows the line drawing set of 13. Background: `docs/research/terminal-engine-libghostty-vs-alacritty.md`.

- `kit::ansi::Lit` holds the new engine in place of `VtEmulator`. nsh-base's `Terminal` view and `Lit`'s colors stay as they are.
- The engine only: its PTY and event loop are not used. Answers to the program's queries still go out as `Reply`.
- Clipboard writes by the program (OSC 52) are dropped, as today.
- Measure before and after, and write it here: time to feed 50 MB of plain and of colored output, size of the release app, memory of a full scrollback.
- **The trial fails** if a test below cannot pass, a screen that is right today breaks, or feeding is clearly slower. Then the engine goes out again and the fix is made in nsh-base (or a wrapper around `VtEmulator`). Write which way was taken and why; 13 follows it.

Whichever engine:

- Composing to one character (NFC) is enough for Vietnamese but not for every script: a mark with no composed form must not be dropped either.
- A mark may come in a later chunk than its letter, after the last column of a row, or after a wide character.

## Done when

- [ ] A failing test first: decomposed `tiếng Việt` shows and copies with its accents, and the cursor is in the same column as for the composed form.
- [ ] The same with the text cut into chunks at every byte.
- [ ] A letter in the last column followed by a mark: no early wrap, no lost mark.
- [ ] A mark with no composed form is kept; a mark at the very start of a row does not panic.
- [ ] Composed text, Chinese and emoji show as before.
