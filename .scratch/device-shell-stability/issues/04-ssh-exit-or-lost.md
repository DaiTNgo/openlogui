# 04: SSH: `exit` ends the Shell, a lost connection reconnects

**Status:** built, not run

**Blocked by:** 01

## What happens

When a Shell's output ends, `start_shell` (`crates/log_nsh/src/devices/shell.rs`) lists `/` over SFTP to guess why. It works: the shell ended. It fails: the connection is lost. Both answers can be wrong:

- **No SFTP on the Server** (or it is slow, or refuses `/`): `exit` reads as lost, so the app connects again and a new Shell opens. The user cannot leave it.
- **The network is back already:** the list goes through `session_with`, which **connects again** when the session is closed. It works, so the app says "The shell ended. Right-click: New Shell" and does not go through its reconnect.

`ShellOutput::next` (`crates/log_core/src/remote/session.rs`) knows more and drops it: `Close`, `Eof` and the end of the channel all become `None`, and the exit status is ignored.

## What to build

1. The transport says why a Shell ended: exited (with its status or signal, when known), or connection lost. `Shell` carries it to the app after the last output.
2. Read on after `Eof`, since the exit status may come after it, up to `Close` or a short limit. An exit status or signal means exited. With neither, look whether **that same session** is closed; never open one to find out.
3. `start_shell` uses the reason for SSH. ADB keeps the `/` guess until 05. `FakeRemote` can give both ends.

## Done when

Over the test sshd:

- [ ] `exit` and `exit 3` say the shell ended, with and without SFTP on the Server, and do not reconnect.
- [ ] A connection cut, and one cut and back at once, goes through `Conn::Lost` and gets a new Shell by itself.
- [ ] A connection that hangs is lost after the keepalive limit, not before.

With `FakeRemote`:

- [ ] Disconnect by the user does not reconnect.

## Comments

**2026-12-24.** Built, **not compiled and not run**. No fault was reproduced first: that needs a run.

- `ShellEnd` (`log_core::remote`, also `log_core::device`): `Exited { status, signal }` or `Lost`. `Shell::ended` is a oneshot that tells it once the output ended.
- `ShellOutput::next` (`crates/log_core/src/remote/session.rs`) reads on after `Eof`, up to 2 s of silence (`END_WITHIN`), keeps the exit status or signal, and `ShellOutput::end` gives it. A channel that ends with neither a status nor a close from the Server is `Lost`. A status that comes before the last output (sshd may do that) does not cut the output.
- When the Server closed the channel and gave no status, `SshRemote::shell` looks at the session the Shell ran on through a `Weak`; it never connects.
- `pipe` reads through the same `ShellOutput`, so a Terminal shell on a Server that never closes its channel ends 2 s after its output.
- `FakeRemote`: `exit` or `exit 3` typed ends a Shell, `exit_shells(status)` too; `drop_shells` is a lost connection.
- As with `ssh`: a job in the background that keeps the terminal open holds the Shell open after `exit`.
- A Server that shuts down may kill the shell first and say so. That reads as ended, not lost, as the ticket asks (a signal means exited).

```sh
# with the test sshd of ticket 01:
scripts/agent-cargo.sh cargo nextest run -p log_core --test device_shell_sshd --success-output immediate exit_ends a_killed a_cut a_hung
# from crates/log_nsh (device_shell_sshd is skipped without the test sshd):
../../scripts/agent-cargo.sh cargo nextest run --test devices_files --success-output immediate device_shell_end device_shell_sshd devices::
```
