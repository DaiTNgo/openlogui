# 02: Effects write files on the UI thread, with a full disk flush

Status: done

**Blocked by:** none

## What happens

`config_file::write_to` and `write_atomic` end in `sync_all` (`log_core/src/fs_util.rs:72`), which on macOS is `F_FULLFSYNC`. These run on the UI thread:

| Where | Written when |
|---|---|
| `bottom/mod.rs:85` `bottom_view.tsv` | each change of the layout: opening a tab of the Bottom View, letting go of a splitter; and once at start |
| `search/history.rs:201` `history.tsv` | each change of the Search or Find history |
| `marks/bookmarks.rs:587` `bottom_tabs.tsv` | each change of the Bookmarks lists, so also choosing a list; and once at start |
| `spaces/store.rs:58` `save_now`, `spaces.json` | up to twice a second while the view changes (typing a Filter, tabs, Bookmarks); also makes the JSON of every Log Space there |

Only `spaces.json` is not written when its text is the same. `layout.update` always notifies, so a layout set to what it was writes the file again.

Measured on this Mac (APFS, 2 KB, 60 writes of a temporary file and a rename): **median 4.1 ms, p95 5.3, max 8.1 with the flush; 0.15 ms without.** At 120 Hz a frame is 8.3 ms, so one write takes half a frame, right when the user pressed a tab. Not measured: a busy disk, Windows, the Cloud PC.

## Measured

2026-12-25, this Mac, dev build of the tests, in the app itself (`tests/perf/effect_cost.rs`): `bottom_view.tsv` at each press of a Bottom View tab, median 5.6 to 6.6 ms (worst 7.7; 19.8 once in the trial run); `history.tsv` for each Search kept, 6.0 to 6.5 ms (worst 8.5). `bottom_tabs.tsv` and `spaces.json` have timers but were not reported on.

**After** (same probe, 2026-12-25): 0.013 ms a Bottom View tab and 0.012 ms a Search kept on the UI thread (were 5.6 and 6.0); the disk is waited for on the writer thread, and at quit.

## What to build

One saver in `log_core::files::config_file`: `write_later(path, text)` gives the text to a single writer thread. It keeps the latest text for each path, skips one equal to what it wrote last, and writes in order. `flush()` waits for it at quit. The three effects and `save_now` use it. `save_now` keeps its text on the UI thread, as it reads signals.

Keep: a write that fails is told once a minute and tried again at the next change; the write at quit is on disk before the app goes.

Not here: the Script of a Terminal Command, written at each key (ticket 05). It is read back right after, so `write_later` alone does not fit it.

## Done when

- [ ] No `effect` calls `write_to` (check with grep).
- [ ] Tests: two texts for one path in a row leave the last one; the same text is written once; `flush` returns after the file is there; a failed write is tried again.
- [ ] Tests that read these files right after a change call `flush` first.
- [ ] Run: `log_space_persistence`, and the Bottom View, history and Bookmarks tests.
