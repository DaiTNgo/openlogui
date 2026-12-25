# 21: The selection and the reading place slide while output comes in

**Status:** wontfix

**Blocked by:** 20 (its choice of where the view changes). 18 makes it rarer, not gone.

Found by reading the code on 2026-12-25, not reproduced yet: start with a failing test. If it cannot be made to fail, say so here and close it.

## What happens

nsh-base's `Terminal` draws a list whose rows are known by their index only. Once the scrollback is full, each new line drops the oldest one and every index means the next line. Then, while output goes on:

- the selection stays on the same rows, which now show other text, so a copy takes the wrong lines;
- someone who scrolled up to read sees the text move away under the eyes.

## What to build

- The selection stays on its text. When that text is dropped from the scrollback, the selection goes with it.
- Scrolled up, the lines on screen stay where they are until they are dropped themselves.
- At the end, new output is followed as today.

A likely way: the emulator counts the lines it dropped, and a row is known by that count plus its index. Clear, a reset, and a change of screen or width begin a new count.

## Done when

- [ ] A test with a full scrollback: select a line, 50 more lines come, Copy gives the line that was selected.
- [ ] The same test with the selected line dropped: nothing is selected, and Copy is disabled.
- [ ] Scrolled up with a full scrollback, 50 more lines move no row on screen.
- [ ] Feeding 50 MB is not slower than before (`feeding_50_mb`).

## Comments

### 2026-12-25

The user decided not to do this: it needs a change in the view of nsh-base, or one of our own. Never reproduced.
