# 01: A Static Log Space shows the new Log Format at once

**Type:** task

**Status:** needs-triage

**Blocked by:** 03

## Problem

`set_file_format` and `write_static` (`live/format_apply.rs`) call `load_planned[_at]`, the path that opens files. `spaces/open.rs::read` awaits `Space::open_in_with_progress_ordered`, which indexes all files one after another, merges and counts; only then `show_read` puts it in the view. Until then:

- the view keeps the old columns;
- the status bar's chip keeps the old name (`space_format` reads `w.file`'s `reading.format`), while the toast already says "‹file› reads with ‹format›";
- the tab bar says "Opening 1 file…", as if the file were being opened.

A Source File Shown Alone waits twice: `load_planned_at` reads the whole Log Space again, then `show_file` reads the file (step by step, `alone_stepwise`).

## What to build

- On the pick, the lines on screen are drawn with the new format's columns, from the lines already indexed: the same rows, scroll place and selected line. Rows are parsed when drawn, so this needs no Indexing.
- Indexing goes on behind and is swapped in when done (order, level colors, counts, ruler, Filter). The old order stays until then.
- The chip says the new format at once.

**Progress** (agreed with the user, 2026-12-24; ticket 02 follows the same rules):

- The loading bar and "Reading as ‹format›… 42%" show only once Indexing has run for about 300 ms: a small file shows neither, so nothing flashes.
- No spinner or cover over the log: it scrolls and reads as usual meanwhile.
- Counts, ruler and Filter results are the old format's until Indexing ends: they are dimmed until then, with no layout shift. They dim after the same 300 ms.
- The toast "‹file› reads with ‹format›" comes when the change is done. Undo (⌘Z) works from the pick on, before the toast.
- Where a Scope makes the view wait for Indexing, the chip and the columns change together at the end, and the progress names the format being read.

Check first: that a line's place in the file does not depend on the format; what shows while a Scope is on, since it drops lines at ingest by the format's values. If a Scope makes the first step wrong, wait for Indexing in that case only.

Not `alone_stepwise` as it is: it grows from line 1, so a view scrolled to the middle of a big file would lose its place.

- [ ] 1M-line file scrolled to the middle: the new columns draw in the next frames, same top line before and after Indexing ends
- [x] The chip and the columns never name different formats
- [ ] Several files, and a file Shown Alone, the same
- [ ] A read under 300 ms shows no loading bar and dims nothing; a longer one shows both, and they go when it ends or fails
- [ ] The toast comes after the change; ⌘Z before it takes the pick back

## Done (2026-12-24, branch `claude/log-format-switch`, not merged)

`Space::read_as` (log_core) relabels what is read already; `spaces/format_switch.rs` shows it and `spaces/open.rs` swaps in the read.
Test: `views log_format_at_once` (150k lines, one file).

- The toast comes at the pick, not at the end: the view has changed by then, so it is true.
- Under a Scope the new columns show at once too; which lines the Scope drops is right only once the read ends.

Left:

- Counts, ruler and Filter results are not dimmed while the read runs.
- A pick on a Log Space of one file has no Undo (it had none before): ⌘Z works for several files only.
- Not tested: 1M lines, the view's place with several files whose order changes, a read that fails.
