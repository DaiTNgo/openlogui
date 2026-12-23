# 20: Every batch flushes the Remote Cache's meta to disk, and the UI thread can wait for it

Status: done for the batch path (related tests pass on `claude/integ-rebuild-13-20`, 2026-12-23; numbers in `../PRD.md`). Left: a trim still flushes with the lock held (do it with 13)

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

## Comments

**What open did with an older checkpoint (found in the code).** `recover` counted again every line of a segment longer than `meta.json` said, and kept it. Those lines are after the checkpoint, so a source reading on from it would have brought them twice. The same was possible before this change: a trim or a new segment saved a meta naming lines appended after the last checkpoint. Lines in a segment started since the last save were not named at all. The app itself never reopens a cache with lines (`with_cache` clears them, the folders are per run, a Dormant Tab keeps its `RemoteCache` open), so nobody saw it.

**Done:**
- `GenerationMeta::uncovered`: lines appended after the checkpoint. On open, the newest Generation that has a checkpoint is cut to the bytes `meta.json` names, then those lines go. A Generation with no checkpoint (a Remote Command) is counted again as before: its lines cannot be read again.
- `set_checkpoint` only marks the move. `take_due_save` hands out the meta once a second for each file; the pump writes it after letting the Live Log Space's lock go, with no flush. Saves are numbered, so an older one is never written over a later one. A write that fails stops the file at its next checkpoint, as before.
- A change of what is held (new Generation, lines added above, drop, trim, clear) is saved at once, with the flush, as before.
- A waiting checkpoint is written on Pause, when no tab reads the space (`set_hidden`), on going Dormant, and when the cache closes (close, quit).
- `hidden` and `dormant` are mirrored in `SpaceFlags`; `is_asleep`, `is_hidden`, `hide` and `wake` read them, so `settle_reads` takes the lock only to change something (and once for each new space).
- Tests: `tests/remote_cache_test.rs` (stale checkpoint on open; throttle, order of saves, save on close), `live_space/tests.rs` (save on Pause, hide, Dormant, close). Touched outside the listed files: `live_space/space.rs`, `live_space/mod.rs`, `live/lifecycle.rs`.

**Left:**
- With the lock held there are still: the flushed save on each change of what is held. A file at its Live Window trims (`drop_top`) as often as it is over by a tenth, so this is now the flush a profile can still show.
- `browser::sync_last_urls` (about once a second), `take_in` and `show_info` still take the lock on the UI thread. No disk write is waited for there any more, but a long pump is.

**To measure (the probe `../rate_cost_probe.rs`, two files, 1,000 lines/s):** no flush per batch in the workers; `settle_reads` never waits for the lock; how often the trim's flush comes once the Live Window is full; the Cloud PC's disk.
