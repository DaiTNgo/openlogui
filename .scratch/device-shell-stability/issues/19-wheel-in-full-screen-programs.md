# 19: The wheel does nothing in `less`, `vim` and `htop`

**Status:** done, the check by hand is in 07

**Blocked by:** None (can start immediately)

Found by reading the code on 2026-12-25, not reproduced yet: start with a failing test.

## What happens

A full-screen program uses the alternate screen, which has no scrollback, so the list of nsh-base's `Terminal` has nowhere to scroll. Neither it nor `kit::emulator` turns the wheel into anything for the program. Most terminals send arrow keys there ("alternate scroll", xterm's mode 1007).

## What to build

While the alternate screen shows, a turn of the wheel sends Up or Down to the program, 3 for each notch; a trackpad's small steps add up to whole lines.

- The app can do this without a change in nsh-base: `on_wheel` around the Terminal. What screen shows, and whether the arrows are `ESC [ A` or `ESC O A` (application cursor mode), comes from the emulator, the way `PasteMode` (`kit/ansi.rs`) already gives bracketed paste. Check first that `on_wheel` is heard over a list that cannot scroll.
- Mode 1007 turned off by the program (`ESC [ ? 1007 l`) is respected; it is on at the start.
- On the normal screen the wheel scrolls the lines, as today.
- With no Shell, and while connecting, nothing is sent.

Not here: the mouse modes themselves (clicks, and the wheel as a mouse event in `htop` or `tmux`). The user chose on 2026-12-24 to only note the mouse.

## Done when

- [x] A test: on the alternate screen a wheel notch sends 3 arrows, in both cursor modes; on the normal screen it sends nothing.
- [x] Small trackpad steps send one arrow per line's height, and a change of direction starts again.
- [x] After the program ends, the wheel scrolls the lines again.
- [x] 07 has the check by hand with `less` and `vim`, on macOS and Windows.

## Comments

### 2026-12-25

`devices/wheel.rs`; `PasteMode` is now `ProgramModes` (`kit/ansi.rs`), with the cursor mode and whether the wheel goes to the program. A sideways wheel, or one with a modifier key held, sends nothing.

**Only the Device Shell:** a full-screen program is not drawn on the Log Terminal's screen.

`htop` and `vim` with `mouse=a` ask for mouse events, which are not here: they get arrows, so in `htop` the wheel moves the selected row.

By hand (07): that the platform's own list does not take or bounce the wheel, and that 3 arrows for a notch feel right on Windows.
