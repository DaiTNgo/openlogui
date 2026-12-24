# 06: A flood of output in the Device Shell stays bounded, and ⌃C works

**Status:** built, not run

**Blocked by:** 01

Takes the Device Shell part of `.scratch/architecture-review/issues/11-bounded-channels.md`; 10 takes the Terminal and Commands.

## What happens

A Shell's output goes through an unbounded channel, over SSH and over ADB. When the Device sends faster than the UI thread takes it (`cat` of a large file), the rest piles up in memory. The transcript itself is capped at 256 KB.

## Check first

How `russh` 0.67 behaves when one channel is not read. If its session loop waits for room in that channel, plain backpressure on a Shell also stops the Live follows, SFTP and keepalive replies on the **same connection**. Write the answer here before choosing.

## What to build

- A bounded output channel. If the check shows other channels stay free, the reader waits for room and the remote side slows down. If not, keep reading and bound it another way (SSH window adjustment, or drop the oldest output and say so).
- The UI takes all that is ready in one go and draws once, not once per chunk.
- Input stays free, and `Close` is heard while a reader waits for room.

## Done when

- [ ] 200 MB sent to a consumer that does not read: what is held stays under a fixed limit (write it here), over SSH and ADB.
- [ ] ⌃C ends a flooding command within 1 s.
- [ ] A Live follow on the same connection keeps getting lines during the flood.

## Comments

**2026-12-24.** Built, **not compiled and not run**.

**Check first** (read in the source of `russh` 0.67.1, not measured): a channel that is not read does not stop the session loop. The window is given back only as the channel is read (`ChannelReadHalf::poll_recv`), and unread data gathers in one place of the channel's queue, up to the window: 2 MiB, the default, which the app keeps. Then the Server stops sending on that channel only. Follows, SFTP and keepalive on the same connection go on. So plain backpressure is enough: the reader waits for room.

- `crates/log_core/src/device/output.rs`: a channel bounded by bytes (`OUTPUT_LIMIT`, 256 KiB). `send` waits for room, `recv` gives all that is there in one piece.
- `Shell::output` is its receiver, over SSH and ADB. `Pipe::output` is still unbounded (ticket 10).
- SSH: `SshRemote::join_input` sends keys in a task of its own and tells the reader about a `Close`, also while it waits for room. `pipe` uses it too: a Close, or letting go of `input`, now ends its reader.
- The app shows one piece, then waits 8 ms when more is there already (`FLOOD_PAUSE` in `start_shell`), so it draws once per piece and hears keys.

**What is held at most, by the design:**

- SSH: under 5 MB: 256 KiB, up to 2 MiB in the reader's hand, 2 MiB in russh's window.
- ADB: 256 KiB, one packet and the read buffer. The system's socket buffers come on top.

For ticket 10: a Command's output comes from `Remote::exec`, whose callback is not async. This channel has no blocking `send` yet.

No test covers that the app draws once per piece.

```sh
scripts/agent-cargo.sh cargo nextest run -p log_core --lib device::output
scripts/agent-cargo.sh cargo nextest run -p log_core --test device_shell_adb a_flood
# with the test sshd of ticket 01:
scripts/agent-cargo.sh cargo nextest run -p log_core --test device_shell_sshd --success-output immediate a_flood
```
