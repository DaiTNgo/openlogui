# 04: SSH: `exit` ends the Shell, a lost connection reconnects

**Status:** ready-for-agent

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
