# 11: The Terminal has no shell of its own on an ADB Device

**Status:** needs-info: done with the fake ADB server, the checks on a real Android device are open (07)

**Blocked by:** 08, 09 (the same code)

## What happens

`CONTEXT.md` (Terminal) and `openspec/specs/terminal/spec.md` say every `!` line on one Device, SSH or ADB, runs in one shell kept there. Over ADB it does not: `AdbRemote` (`crates/log_core/src/device/adb.rs`) has no `pipe`, so it gets the default in `remote.rs:232`, an error saying "cannot run commands".

Each `!` line then runs through `exec`. `!cd /sdcard` followed by `!pwd` does not give `/sdcard`, `export` is lost, and a command that asks for input gets none. The console says so again after every `RETRY` (60 s).

Found by reading the code on 2026-12-24; not run on a device.

## What to build

1. **Transport:** `AdbExec` can open a command on a PTY: the service `shell,v2,pty,TERM=xterm-256color:<command>` with a window size packet after OKAY. `start_login` (`crates/log_core/src/adb/shell.rs`) does this today with no command.
2. **`AdbRemote::pipe`:** 200 x 50 as over SSH (`PIPE_COLS`, `PIPE_ROWS`: share them), everything as `ExecOut::Stdout`. Its two tasks end together and close the socket, as in `AdbRemote::shell`: share that code. When 10 is in, its output is bounded the same way.
3. **`LAUNCH`** (`crates/log_nsh/src/terminal/shell.rs`) names `/bin/sh`, which older Android versions may not have. Find `sh` through `PATH`, and use it when `SHELL` is unset. SSH must keep working.
4. **`init_block` under Android's shell** (mksh, with toybox tools). Check on a device, and write the answers here:
   - are `printf` (with `\036`), `sort` and `head` there;
   - does `set +o emacs +o vi` stop its line editing, so that the echo is exactly the line sent;
   - does the prompt mark print as it is;
   - does a ⌃C give the prompt mark back, so that `__lnse_<n>` can ask for the folder;
   - how long a line it takes (`LONGEST` is 4000).
5. **Stop:** ⌃C, then `kill -KILL <pid>` through `exec` after 2 s, as over SSH.
6. **No shell v2:** no shell of its own there; each line runs on its own, said once and not tried again (09, point 3).

Not here: Follow the Shell's folder over ADB, `su` or `run-as` sessions, and Terminal Commands, which never run in this shell.

## Done when

- [ ] Fake ADB server (`crates/log_core/tests/adb_fake_server.rs`): the service string and window size are right; input, output, `Close` and a dropped socket all end the pipe.
- [ ] `LAUNCH` and `init_block` still pass their existing tests with the local shells, and with mksh when it is installed.
- [ ] On a real device or emulator: `!cd /sdcard` then `!pwd`; `!export A=1` then `!echo $A`; an exit status; `!read x` answered from the prompt; Tab for a file and a command.
- [ ] There too: Stop on `sleep 300` keeps the shell and its folder; a command that ignores ⌃C is killed and the next line starts a new shell in the same folder.
- [ ] Unplugged and plugged back: the next `!` line starts a shell in the last folder and says what was lost.
- [ ] A device without shell v2: each line runs, and the note comes once.
- [ ] The Android versions tried are written under `## Comments`.

## Comments

**2026-12-24.** Built, **not compiled and not run** (several agents share the machine, and there is no Android device). Every box above waits for a run.

- `AdbExec::start_on_pty` (`adb/shell.rs`): a command on a terminal; `start_login` uses it.
- `AdbRemote::pipe` (`device/adb.rs`): 200 x 50 (`PIPE_COLS`, `PIPE_ROWS`, now in `device/remote.rs`), joined by `join_pty` as the Device Shell is, so its output is bounded as in 10. Without shell v2 it says "<name> cannot run commands", which 09 reads as said once and not tried again.
- `AdbRemote::live_settings`: whether a session is up. Without it 09 would take every failed start for a lost connection.
- `LAUNCH` finds `sh` through `PATH`, also when `SHELL` is unset or names a file that is not there. This holds for SSH too.
- `init_block` also turns off `gmacs`, the third line editor of mksh and ksh.

Tried by hand on 2026-12-24 on a Mac, the text of `LAUNCH` and `init_block` on a pseudo-terminal: bash, zsh, dash and ksh keep state, give the marks, the exit status and the echo, and take a ⌃C; csh and tcsh as the login shell run `LAUNCH`. mksh and fish are not installed there.

**Open, only a real device can answer** (nothing in the code was proved for these):

1. Are `printf` (with `\036`), `sort` and `head` there? Only Tab needs `sort` and `head`; the marks need `printf`.
2. Does `set +o emacs +o vi` (and `gmacs`) stop mksh's line editing, so that the echo is exactly the line sent?
3. Does the prompt mark print as it is?
4. Does a ⌃C give the prompt mark back, so that `__lnse_<n>` can ask for the folder?
5. How long a line does it take (`LONGEST` is 4000)?

**Doubtful:** when a device is unplugged just as a shell starts, adb's list may still name it for a moment. The failed start then counts as `Later` (a minute on their own) and not as a lost connection.

```sh
scripts/agent-cargo.sh cargo nextest run -p log_core --test device_shell_adb --test adb_fake_server
# from crates/log_nsh:
../../scripts/agent-cargo.sh cargo nextest run --lib terminal::shell
../../scripts/agent-cargo.sh cargo nextest run --test terminal_commands terminal_shell
```
