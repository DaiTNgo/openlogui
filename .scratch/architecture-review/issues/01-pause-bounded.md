# 01: Pause keeps reading live sources into an unbounded queue

**Type:** task

**Status:** needs-triage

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
