# 02: The Device Shell does not start under csh/tcsh, and the reason is swallowed

**Status:** ready-for-agent

**Blocked by:** 01

## What happens

`SHELL_COMMAND` (`log_core/src/device/ssh.rs:32`) is `echo __LOG_NSH_PID=$$; exec "${SHELL:-/bin/sh}" -l`. sshd gives it to the user's **login shell**, which may not be POSIX.

Run locally on 2026-12-24 with `/bin/csh -c` and `/bin/tcsh -c`: `Bad : modifier in $ '-'.`, exit 1. The same line inside `exec /bin/sh -c '…'` worked in csh, tcsh, dash and zsh. fish very likely fails too (`$$` and `${…}` are not fish syntax); it was not installed, so not tried.

The user does not see why: `shell()` (`ssh.rs:744`) holds output back until `strip_pid` finds the pid line or 256 bytes came. A shorter message followed by the end of the channel is dropped. This also hides short refusals such as `nologin`'s.

**Decided 2026-12-24 by the user:** Files following the Shell's folder stays, so the pid line stays too.

## What to build

1. Wrap the line: `exec /bin/sh -c '…'`, as `LAUNCH` does (`log_nsh/src/terminal/shell.rs`). The shell that ends up running is still `$SHELL -l`.
2. When the output ends with the pid line not found, send what was held back.
3. `strip_pid` works on bytes, not on `from_utf8_lossy` text: a character split between two reads is damaged today.

## Done when

- [ ] A test runs the constant through every shell of `/bin/sh`, bash, zsh, dash, csh, tcsh and fish that is installed, and finds the pid line.
- [ ] A test: output under 256 bytes with no pid line, then the end, reaches the Shell.
- [ ] A test: a UTF-8 character cut right after the pid line arrives whole.
- [ ] Over the test sshd: the Shell starts, the pid is found and `echo` works with bash, zsh, dash, csh, tcsh and fish (those installed); a `nologin` refusal is shown.
- [ ] Follow the Shell's folder still works (`device_shell_folder`).
