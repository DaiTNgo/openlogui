# 11: The Terminal has no shell of its own on an ADB Device

**Status:** ready-for-agent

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
