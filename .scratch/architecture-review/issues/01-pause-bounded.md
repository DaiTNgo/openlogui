# 01: Pause keeps reading live sources into an unbounded queue

**Type:** task

**Status:** code done `worktree-agent-a99c27f12783d38fd`, tests not run

**Blocked by:** None

## Problem

`LiveSpace::pause` (`log_nsh/src/live/held.rs:2153`) only sets `paused`. It sends nothing to the sources. Only `set_hidden` (`held.rs:1909`) sends `SourceCommand::Pause`. While Paused, `pump` keeps draining every channel into `f.pending: VecDeque` (`held.rs:2037-2060`) with no limit; only the Scope trims it. So the bounded `Outbox` and the "hold at most the Live Window while Paused" logic in `log_core/src/live/command.rs:225-330` are bypassed.

A fast command or file left Paused over lunch grows memory without a ceiling. On the Cloud PC (no GPU, shared RAM) that ends in a crash.

## What to build

- Pause sends `SourceCommand::Pause` to the sources, as hidden does, so the source-side window applies. Or: cap `pending` at the Live Window and emit a `Skipped` count when lines are dropped.
- The Paused status shows how many lines were skipped, if any.
- A test with `FakeRemote` / `fake_shell`: Pause a fast source, push more than the window, check `pending` stays bounded and Resume shows the newest lines plus the skip count.

- [ ] Memory held while Paused is bounded by the Live Window
- [ ] Skipped lines are counted and shown
- [ ] Test covers it

## Decision (2026-12-25): cap the queue, do not pause the sources

The problem was still there: `LiveSpace::pump` (`log_core/src/live_space/space.rs`) put every event in `LiveFile::pending` with no limit. Now `live_space/pending.rs` holds it: past a Live Window of lines per file the oldest go, and one `BreakKind::Skipped(n)` stands where they were (the event sources already use for this).

Why not `SourceCommand::Pause`, as a hidden tab does:

- It loses lines without a count on a Logcat over ADB: the output waits in the socket, then the phone's own buffer turns over. The remote program can block for as long as the user is at lunch.
- A Remote File rotated twice while Paused loses the file in between; read on, it is kept as Generations.
- "N waiting" would stay at 0: a paused source does not read, so it cannot say how much came.
- Each source does it in its own way; the queue is one place for all of them, and each file keeps its own window (L13).
- Hidden already uses that command. Pause and hidden together would need to know which of the two still holds the source.

What follows from it:

- The Scope judges lines before they are counted, as before, so a dropped line is never "left".
- Lines that left never got a place (`first`, `next_seq`), so Bookmarks, line keys and `arrived` do not count them. Lines held before Pause leave by the usual trim on Resume.
- Breaks between two lines that left go with them; the last start of a Generation stays. Checkpoints with nothing between them become one.
- The lines on the two sides of the gap are in two Generations of the Remote Cache, so the place of the oldest line on the Device is not worked out over the gap.
- `Skipped` from a source (a Remote Command or Browser Console no tab read for long) now draws the same Break; before, only the top strip changed.
- Rule L1 in `CONTEXT.md` said nothing is skipped on Resume; it now says up to the Live Window.

Known limits: ERROR lines that left are not in the tab's count of new errors. If more than a tenth of a Live Window comes in the very pump that resumes, the Break leaves with the lines around it, like any Break.

Tests: `cargo test -p log_core live_space` (`pending::tests::*`, `what_waits_while_paused_…`, `the_count_of_lines_that_left_while_paused_…`, `a_gap_after_a_pause_…`), and `log_nsh` `--test live live_pause_window`.
