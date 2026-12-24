# 08: Closing a Log Space leaves its running `!` command

**Status:** ready-for-agent

**Blocked by:** None

## What happens

`close_space` (`log_nsh/src/terminal/shell.rs`) closes the shells it finds in `SLOTS`. While a command runs, its shell is not there: `take` moved it into the running `run`. So the slot is removed and the shell gets no `Close`.

`run` ends early only when `sink.live()` is false, and `TermSink::live` compares `run_gen`, which only the Terminal's Stop moves on. Closing the Log Space, or letting it go Dormant, does not.

So `!tail -f x` followed by closing the Log Space can keep running on the Device for as long as something else holds the connection. `t.busy` also stays on. When the command does end, `put_back` makes the slot again (`or_default`) for a Log Space that is gone, and its idle shell is never closed. The same holds for one closed while its shell is starting or a Tab is answered.

`CONTEXT.md` (Terminal) says the shell lives until the Log Space is closed or goes Dormant.

## What to build

1. A closed slot is remembered as closed for whoever holds its shell: `run`, `start`, `complete`, `ask_end` and `stop` see it, close the shell and do not put it back.
2. A running command gets what Stop gives: ⌃C, then the kill after `STOP_WAIT`. Check the order against `release_device`, which may drop the connection first; then nothing more is needed.
3. The Terminal's `busy` and `feeding` are cleared, only when the run belonged to that Log Space.
4. A Dormant Log Space that wakes starts a new shell as today.

## Done when

- [ ] A test (FakeRemote): close the Log Space while a command runs, with another Log Space on the same Device: the shell gets ⌃C and then `Close`, and no slot is left.
- [ ] The same for Dormant, and for a close while the shell starts.
- [ ] The Terminal of another Log Space takes a line at once after the close.
- [ ] A command of another Log Space is not stopped.
- [ ] Once 01 is in, over the test sshd: `sleep 300` is gone from `ps` after the close.

## Comments

**2026-12-24:** built, not run (no build, check or test was run: several agents share the machine). Every box above waits for a run.

- `terminal/shell.rs`: whoever takes a shell out holds a `Hold` on its slot. `close_space` turns the slot's `closed` on and drops the slot. From then on `run`, `start` (with `open`), `complete`, `ask_end` and `stop` close the shell they have and never make the slot again. A running command gets ⌃C, then the kill after `STOP_WAIT`, as with Stop.
- Order against `release_device`: it runs right after `close_space`, and the holder sends its ⌃C up to 200 ms later (`TICK`). When the connection goes first, the shell's output ends and nothing more is sent.
- `Term::forget_shells` ends the run when its `!` line belonged to that Log Space (new `run_space`): `busy` and `feeding` are cleared and the console says "Stopped". A Terminal Command (`/name`) is left running, as before: it does not run in this shell.
- Found on the way: a run already stopped still cleared `feeding`, which by then could be the next run's of another Log Space. `TermSink::feeding` now does nothing once its run is stopped.
- Found on the way: a line stopped while its shell was starting was still sent, or run on its own, for a moment. It no longer is.
- "No slot is left" is checked by a unit test, and over the app by a woken Log Space that starts a new shell without "Shell restarted".
- Left: the last box (the test sshd) waits for 01.

To run, from `crates/log_nsh`:

```
../../scripts/agent-cargo.sh cargo nextest run --lib terminal::shell
../../scripts/agent-cargo.sh cargo nextest run --test terminal_commands terminal_shell
../../scripts/agent-cargo.sh cargo nextest run --test terminal_commands terminal_ask_stop
```
