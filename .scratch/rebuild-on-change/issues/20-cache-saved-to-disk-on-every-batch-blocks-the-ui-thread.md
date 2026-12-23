# 20: Every batch flushes the Remote Cache's meta to disk, and the UI thread can wait for it

Status: needs-triage

Found in a profile (2026-12-23, `sample` for 4 s of `../rate_cost_probe.rs`, Row Order Received, two files, 1,000 lines/s), then read in the code. Not a rebuild, but a cause of lag in every Row Order.

**Measured** on a Mac's own disk, from the samples:
- The workers wait about 115 ms of every second in the flush (`File::sync_all`, F_FULLFSYNC), and about 15 ms more in the rename.
- The UI thread waited about 60 ms in those 4 s for the lock of the Live Log Space, all of it in `settle_reads` → `is_asleep`. How long the longest single wait was is not known.

**Why:**
- `LiveFile::apply_noted` (`log_core/src/live_space/file.rs`) → `RemoteCache::set_checkpoint` → `save` → `write_atomic`: `meta.json` is written, flushed and renamed for each file on each tick that brings lines. The cost grows with the files that write, not with the lines.
- It runs inside `LiveSpace::pump`, with the Log Space's lock held.
- `settle_reads` (`live/pump.rs`) takes the same lock on the UI thread at each tick; `read_space` and `with_space` have many other callers there.

A slower disk makes each wait longer. The Cloud PC was not measured.

The flush protects little here: `append_with` does not flush the lines themselves, so after a power cut the meta can already name lines that are not on the disk.

**Do:**
1. Save the checkpoint without the flush (`write_whole_with` is there for a copy that can be read again), and at most about once a second for each file, plus on Pause, close and quit. Check first what a checkpoint older than the lines held does on open: lines must not come twice.
2. Do not write to the disk with the lock held.
3. `is_asleep` and `hidden` read on each tick: keep them outside the lock.

**Done when:** no flush per batch in a profile of the probe, the UI thread does not wait for the lock, and a crash between two saves loses or repeats no line on the next open.
