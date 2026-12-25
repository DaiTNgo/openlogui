# 05: Typing in a command's Script writes the file, with a full disk flush, at each key

Status: done

**Blocked by:** none

## What happens

Not an effect, but the most frequent disk write on the UI thread. It was there before; the first pass, which looked at effects only, missed it.

`commands/tab.rs:255` (Script) and `:280` (What it does) call `set_field` (`commands/actions.rs:245`) on every change of the text. Each key, on the UI thread:

1. `store::put` reads the whole `.toml` and parses it, then writes it with `write_atomic`, which ends in `sync_all`;
2. `reload_now` finds the Project's folder on the disk, reads and parses every commands file (the Project's, the user's, each Set's), and compares all of it.

The write alone was measured for ticket 02 at a median of 4.1 ms, p95 5.3, on this Mac with a 2 KB file. The reads come on top and grow with the number of Sets. Not measured on Windows.

## Measured

2026-12-25, this Mac, dev build of the tests, `tests/terminal_commands/script_key_cost.rs`, 34 keys, each writes and reads once:

| Per key | 1 extra Set | 10 Sets |
|---|---|---|
| Write (`store::put`) | 5.1 ms (worst 7.4) | 5.2 ms (worst 6.2) |
| Read all again (`reload_now`) | 0.4 ms (worst 0.5) | 1.3 ms (worst 1.9) |

**After** (same probe, 2026-12-25): 34 keys make 1 write (4.8 ms) and 1 read (0.5 to 0.7 ms), 300 ms after the last key. That one write is still on the UI thread. The quit hook has no test: the headless platform does not run it.

## What to build

- A key changes the draft only. The file is written a moment after the last key (300 ms, say), and at once when the field loses the focus, the tab closes, the command runs, and at quit.
- One write, then one `reload_now`.
- What reads the command from its file (Run, Copy, Undo's `snapshot`, an agent's `list_commands`) writes what waits first.
- `follow_files` must not put the file's older text over a draft whose write still waits.

## Done when

- [ ] Ten keys typed in a row write the file once, and it holds the last text.
- [ ] Run right after the last key runs what was typed; closing the tab or quitting loses nothing.
- [ ] A file that cannot be written still says why in the tab's head.
- [ ] The file changed outside while a write waits: nothing typed is lost.
- [ ] Run: the Commands tests.
