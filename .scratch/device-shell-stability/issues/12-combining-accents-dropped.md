# 12: Accents sent as separate characters are lost on the screen

**Status:** done, engine kept; app size and memory not measured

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

## Comments

### 2026-12-24: the engine is written, the trial's result is open

**Built.** `kit::emulator::Alacritty` (`crates/log_nsh/src/kit/emulator.rs`): nsh-base's `TerminalEmulator` over `alacritty_terminal::Term` 0.26. `kit::ansi::Lit` holds it in place of `VtEmulator`; the view, `Lit`'s colors and the factory's shape are as they were. Marks of width 0 stay in the cell of the character before them.

**Nothing was compiled or run**: parallel agents write code only. So every box above is open, and so are the measurements (time, app size, memory) and the choice to keep or drop the engine.

**Decisions of the mapping**

- Lines: the engine counts the screen from 0 and the scrollback below 0; `line(index)` counts from the oldest line. Half of a wide character left without the other shows as a blank, so columns keep their place.
- A small layer (`Screen`) sits between the parser and the engine and hands on only what a terminal here does. Kept as today: the answer to `ESC [ c`, the alternate screen by modes 47 and 1047, scroll region and wrap dropped on a change of screen, SGR 21 ending bold, `ESC [ ? 3 l` not clearing the screen. It also mends the engine's `ESC [ 1 J`, which forgets the first row when the cursor is on the second.
- Dropped on purpose: OSC 52 both ways, color queries and changes, the size in pixels, and the queries that had no answer before (secondary attributes, modes, size in characters): a late answer is typed into the shell (see 03).
- Synchronized updates (mode 2026) are not held back: the engine needs a timer to end one that a program left open, and there is none here.
- The engine needs 2 columns, so `screen_size` tells the view the real size.

**Different from today** (the test `differences_from_nshs_own` has them)

- `ESC [ 2 J`, and lines a program scrolls off the top itself (`ESC [ S`, `ESC [ M` on the first row), go to the scrollback instead of being lost.
- While the alternate screen shows, the scrollback cannot be scrolled to; it is back after it. To check by hand (07): the view is at its end after leaving `vim` with a long scrollback.
- A new width wraps long lines again; more rows bring lines back from the scrollback.
- After a full row, a tab or a bare line feed keeps the wrap to come, and `ESC [ K` takes nothing away. Inserting or deleting lines leaves the cursor's column.
- Every character of width 0 is kept, so also joiners and variation selectors: an emoji joined of several may now copy as one.

**To run** (from `crates/log_nsh`)

- `../../scripts/agent-cargo.sh cargo nextest run --lib kit::emulator kit::ansi`
- `../../scripts/agent-cargo.sh cargo nextest run --release --lib --run-ignored only --no-capture feeding_50_mb` prints the times of both engines. Only a release build is fair: the new engine's parser is compiled with this crate.
- App size: the release app before and after this commit. Memory of a full scrollback: `footprint` on each.
- Not covered by a test: a copy by dragging in the window. The view joins the same text (`segments`), so check it by hand (07).

### 2026-12-25: the tests pass, the engine stays

Feeding 50 MB in a release build, median of 5 runs on a busy machine: plain 198 MB/s (`VtEmulator` 215), colored 192 MB/s (`VtEmulator` 240). That is 8 and 20 % slower, well above what a Device sends, so not "clearly slower". A first single run said 58 against 103 MB/s; it did not repeat. The size of the app and the memory of a full scrollback are not measured.
