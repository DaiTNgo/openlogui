# 13: Boxes drawn with the old line drawing set show as letters

**Status:** ready-for-agent

**Blocked by:** 12 (its trial chooses the engine). If `alacritty_terminal` stays, the set comes with it and this ticket is mostly its tests.

## What happens

Programs may draw boxes by switching to the DEC line drawing set (`ESC ( 0`) and sending letters: `lqqqk` is a top border. nsh-base 0.11's emulator has no character sets: `esc_dispatch` (`term/vt.rs`) ignores the switch, so the letters themselves show. The app asks for `TERM=xterm-256color`, whose description offers this set, so ncurses programs such as `dialog` and `mc` may use it.

Found by reading the code on 2026-12-24; not reproduced yet, and which programs use it with a UTF-8 locale was not checked.

## What to build

- G0 and G1 can each be ASCII (`ESC ( B`, `ESC ) B`) or line drawing (`ESC ( 0`, `ESC ) 0`); SO and SI (`0x0e`, `0x0f`) choose between them.
- In line drawing, `` ` `` to `~` show as their Unicode characters, as xterm does.
- Save and restore of the cursor (`ESC 7`, `ESC 8`, and entering or leaving the alternate screen) keep the sets; a reset (`ESC c`) puts ASCII back.
- In the engine chosen in 12.

## Done when

- [ ] A failing test first: `ESC ( 0 lqqk ESC ( B` shows `┌──┐`, and text after it is plain.
- [ ] The same through G1 with SO and SI, and with a sequence cut between chunks.
- [ ] Save, restore, the alternate screen and reset are covered.
- [ ] `dialog --msgbox` or `mc` on a real Device shows whole boxes (07 has the check).
