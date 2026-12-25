# 05: ADB: `exit` ends the Shell, an unplugged device reconnects

**Status:** done with the fake ADB server; no real device tried

**Blocked by:** 04 (the reason a Shell ended)

## What happens

Over ADB the app also lists `/` on the device to guess why a Shell ended. A device that refuses or is slow to list `/` makes `exit` read as a lost connection. The shell v2 exit packet says it plainly, and `AdbRemote::shell` drops it.

## What to build

1. Shell v2: an exit packet means exited, with its status. The socket closing without one means lost.
2. The old `shell:` has no exit packet: use whether the device is still in adb's list, which `lost_signal` already watches. Allow for the list changing a moment after the socket closes.
3. The `/` guess goes for good.

## Done when

- [ ] Fake ADB server, with and without shell v2: `exit` and an unplugged device are told apart.
- [ ] After a replug the Device gets a new Shell by itself.
- [ ] Nothing lists `/` to find out why a Shell ended.

## Comments

**2026-12-24.** Built, **not compiled and not run**.

- `join_pty` in `crates/log_core/src/device/adb.rs` joins a PTY socket's reader and writer to the app (`Joined`: `output`, `input`, `ended`). `AdbRemote::shell` uses it; ticket 11 can use it for `pipe`.
- Shell v2: the exit packet is `Exited` with its status, a socket closed without one is `Lost`.
- The old `shell:`: after the socket closes, adb's list is watched for up to 1 s (`LIST_WITHIN`). So `exit` on such a device says that it ended up to 1 s later.
- A write that fails no longer ends the reader, which could drop the exit packet.
- The `/` guess is gone from `start_shell`.

```sh
scripts/agent-cargo.sh cargo nextest run -p log_core --test device_shell_adb --test adb_fake_server
# from crates/log_nsh:
../../scripts/agent-cargo.sh cargo nextest run --test devices_files device_shell_end devices_adb
```
