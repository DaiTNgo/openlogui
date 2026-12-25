# 20: A long line is copied in pieces

**Status:** wontfix

**Blocked by:** None

Found by reading the code on 2026-12-25, not reproduced yet: start with a failing test.

## What happens

A line longer than the window goes on in the next row. The view does not know that the two rows are one line: `TerminalLine` (nsh-base, `term/emulator.rs`) has only its runs. So Copy, ⌘C and Copy all put a line break between them, and a long command or URL that is pasted back is cut.

## What to build

A copy gives a line that the terminal wrapped as one line, with no break and no lost space at the join. A line break the program printed stays.

- The engine knows it: `alacritty_terminal` marks the last cell of a wrapped row (`Flags::WRAPLINE`).
- The view has to pass it on. nsh-core has what is needed: `continues_text(true)` on the first text of a row joins it to the row before in a copy. nsh-base's `row` sets it only within a row.
- Copy all (`TerminalApi::text`) needs the same rule.

## To decide first

nsh-base's `Terminal` must change for this and for 21:

- **a)** a change in nsh-base itself (a `wrapped` flag on `TerminalLine`), sent to its repository, and used here once it is released; or
- **b)** a view of our own in `kit`, starting from nsh-base's.

Recommended: **a**. It is a small change, and b means keeping about 1,600 lines (`term/mod.rs`) in step with nsh. Choose b only together with Find, links and the mouse, which the README leaves for later.

## Done when

- [ ] A test: a line of 3 rows is copied as one line, with ⌘C, with Copy in the menu and with Copy all.
- [ ] Two lines, the first exactly as wide as the window and ended by a line break, stay two.
- [ ] A space at the join, a wide character moved to the next row, and an accent of 12 are right.
- [ ] After the window gets wider or narrower the copy is the same.

## Comments

### 2026-12-25

The user decided not to do this: it needs a change in the view of nsh-base, or one of our own. Never reproduced.
