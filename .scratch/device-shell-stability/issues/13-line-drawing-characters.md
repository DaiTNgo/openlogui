# 13: Boxes drawn with the old line drawing set show as letters

**Status:** done with 12's engine; `dialog` or `mc` on a real Device is in 07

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

## Comments

### 2026-12-24: comes with the engine of 12, not run yet

- The engine of 12 has the sets of G0 and G1 and the table; it saves them with the cursor. It does not save which of the two is in use (SO, SI), so `kit::emulator::Screen` keeps that for `ESC 7` / `ESC 8`, for `ESC [ s` / `ESC [ u` and for the alternate screen by 1049, and forgets it on `ESC c`.
- Leaving the alternate screen by 47 or 1047 does not restore the cursor, so the sets in use there stay too.
- If the trial of 12 fails, this goes out with it.

**Not run**: nothing was compiled, so the boxes above are open. `dialog` or `mc` on a real Device is for 07.

**To run** (from `crates/log_nsh`): `../../scripts/agent-cargo.sh cargo nextest run --lib kit::emulator`. The tests of this ticket: `line_drawing_shows_boxes_and_text_after_it_is_plain`, `shift_out_and_in_choose_the_set`, `every_character_of_the_line_drawing_set`, `the_saved_cursor_keeps_the_sets`, `the_alternate_screen_takes_the_sets_and_gives_them_back`, `a_reset_puts_plain_text_back`.
