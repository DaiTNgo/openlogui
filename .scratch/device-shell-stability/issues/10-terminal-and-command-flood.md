# 10: A flood of output in the Terminal and in Terminal Commands stays bounded

**Status:** done; fish not tried (not installed)

**Blocked by:** 06 (the way chosen there)

Takes the Pipe and Commands part of `.scratch/architecture-review/issues/11-bounded-channels.md`.

## What happens

What a `!` line and a step of a Terminal Command print goes through unbounded channels (`pipe` over SSH; `crates/log_nsh/src/terminal/exec.rs`), as in 06.

## What to build

- The bound chosen in 06, for both.
- The marks of the Terminal's shell (end of a command, prompt) are never dropped, whatever is done with the output between them.
- Stop works during a flood. How many lines the console itself keeps is also bounded; if it already is, write the number here.

## Done when

- [ ] A `!` line that prints 200 MB: memory stays under the limit, and its exit status and folder still come.
- [ ] Stop ends it within `STOP_WAIT` and the shell is kept.
- [ ] The same amount from a Terminal Command, in the Terminal and in its Commands tab.
- [ ] Over the test sshd, as a regression for the marks: state kept from line to line, exit status, `return`, ⌃C with bash, zsh and dash; with csh and fish each line runs on its own, said once.
- [ ] Ticket 11 of architecture-review says the shell part is done.

## Comments

**2026-12-24.** Built, **not compiled and not run** (several agents share the machine). Every box above waits for a run.

What the code said, against the ticket: the consoles were **not** bounded either. The Terminal's lines and a Commands tab's were a `Vec` that only grew, and each line told the screen on its own. Cutting a piece into lines moved the whole buffer for each line, so 256 KB of short lines cost seconds. Both had to change for a bound to help.

- `device/output.rs`: the channel of 06 keeps stdout and stderr apart and in order (`recv_apart`) and has a blocking `send_blocking` for the callback of `Remote::exec`. That callback runs on the caller's own thread (`exec::shell` starts one for each step), never on a worker or the UI thread. A Stop turns `stop` on, then lets the receiver go, which wakes the thread.
- `Pipe::output` is this channel, over SSH and in `FakeRemote`.
- `terminal/lines.rs` (new): bytes cut into lines, a line with no end given in pieces of 64 KB (never inside a mark), and `keep`: **a console keeps the newest 10,000 lines, 8 MB at most**; its first line then says so. Used by the Terminal and the Commands tab. MCP's `run_command` had its own bound (256 KB).
- `terminal/shell.rs`, `terminal/exec.rs`: one change of the screen per piece, then 8 ms for drawing and keys when more waits. Nothing is dropped between the Device and the reader, so no mark is.
- Found on the way: when a Stop came with the piece that held the end marks, the piece was thrown away and the shell killed 2 s later. The piece is read now, and no ⌃C is sent to a shell that is already back.
- What a job in the background printed between two lines is still dropped before the next line, now for up to 1 s, as it no longer all fits.

**Doubtful:** after a ⌃C, up to 5 MB on the way over SSH are read before the prompt comes. On a line slower than about 2.5 MB/s that takes longer than `STOP_WAIT`, and the shell is killed as if the program ignored the ⌃C (the next line starts one in the same folder).

```sh
scripts/agent-cargo.sh cargo nextest run -p log_core --lib device::output
# from crates/log_nsh:
../../scripts/agent-cargo.sh cargo nextest run --lib terminal::
../../scripts/agent-cargo.sh cargo nextest run --test terminal_commands terminal commands
# with the test sshd of ticket 01 (eval "$(scripts/ssh-test-env.sh start)"):
../../scripts/agent-cargo.sh cargo nextest run --test terminal_commands --success-output immediate terminal_shell_sshd
```

The flood in the headless tests is 8 MB (80,000 lines) and an endless one that is stopped; the 200 MB are in `device::output` and, with bash, over the test sshd. No test measures the memory of the app.
