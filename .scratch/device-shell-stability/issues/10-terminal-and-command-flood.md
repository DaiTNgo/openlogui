# 10: A flood of output in the Terminal and in Terminal Commands stays bounded

**Status:** ready-for-agent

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
