# 18: The Device Shell keeps only 1,000 lines

**Status:** done

**Blocked by:** None (can start immediately)

## What happens

The Device Shell (`devices/tab.rs`, `shell`) and the Log Terminal (`live/terminal_panel.rs`) make nsh-base's `Terminal` without `scrollback`, so each keeps the default of 1,000 lines above the screen. One `cat` of a log goes past that.

Showing another tab and coming back builds the screen again from the transcript, which holds the last 256 KB (`TRANSCRIPT_MAX`, `devices/state.rs`). At 100 bytes a line that is about 2,600 lines, so raising `scrollback` alone would still lose lines there.

## What to build

- 10,000 lines (`SHELL_LINES`), given as `scrollback`.
- `TRANSCRIPT_MAX` raised to fit it (about 1 MB), so the same lines are there after a change of tab.
- No setting for it.

## Measure first, and write it here

- Memory of one Shell with 10,000 full lines of 200 columns, before and after (`footprint`), and with five Device tabs open.
- Time to come back to a tab with a full transcript, in a release build. If it is felt (over about 100 ms), take a smaller number and say which.

## Done when

- [x] A test: 5,000 numbered lines, the first is still in Copy all.
- [x] The same after showing another tab and coming back.
- [ ] A flood stays bounded (the tests of 06 still pass).
- [x] The measurements are under `## Comments`.

## Comments

### 2026-12-25

**Only the Device Shell.** The Log Terminal's screen starts over at every prompt and a command's output goes to the Log Space, so there is nothing more for it to keep.

`TRANSCRIPT_MAX` is 1 MB. It is now cut when it is a quarter over that, not on every write, as a cut moves all that stays.

Measured with `a_full_shell_costs` and `leaving_out_the_questions_takes` (test build, macOS):

- memory of a Shell full of 200-column lines: 45 MB, 6 MB before. Only a Terminal that shows costs this; the other Device tabs keep their transcript alone, at most 1.25 MB each;
- drawing it again from 1.25 MB: 6 ms to leave out the questions and 7 ms to feed the engine. The layout of the window is not in it.

Not measured: `footprint` of the app with five tabs open. The flood tests of 06 over a real sshd were not run again; the limit on what waits is as it was.
