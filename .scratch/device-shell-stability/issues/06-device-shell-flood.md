# 06: A flood of output in the Device Shell stays bounded, and ⌃C works

**Status:** ready-for-agent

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
