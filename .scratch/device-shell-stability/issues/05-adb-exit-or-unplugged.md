# 05: ADB: `exit` ends the Shell, an unplugged device reconnects

**Status:** ready-for-agent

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
