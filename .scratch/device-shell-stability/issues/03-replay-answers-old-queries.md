# 03: Coming back to the tab can type into the shell

**Status:** ready-for-agent

**Blocked by:** None

## What happens

When a Device tab's Terminal is made again (back from Device Settings, or from another tab; closing the tab disconnects and clears the transcript, so that is not a case), `attach_term` (`log_nsh/src/devices/shell.rs`) writes the whole kept transcript to the new emulator.

If a program had asked the terminal something, the question is in the transcript. nsh-base 0.11's emulator answers `ESC[6n`, `ESC[5n` and `ESC[c` (`term/vt.rs`), and `Term::write` emits each answer as `TerminalEvent::Data`, the same event as typed keys. So `term_input` sends the answer to the Device: text such as `[1;3R` can appear at the prompt. While connecting, it would go into the answer of the Sign-in Prompt.

Also: `write_term` cuts the transcript to `TRANSCRIPT_MAX` (256 KB) at any byte, so a replay can start inside an escape sequence or a character and show its tail as text.

## What to build

1. Answers produced by a replay are not sent. `TerminalApi::write_bytes` handles events before it returns, so a "replaying" flag around that one call, checked where `TerminalEvent::Data` is handled, should be enough; check that the event is delivered synchronously. Else strip the queries from the bytes replayed.
2. Answers to **new** output still go to the Device (vim and others need them).
3. Cut the transcript at a line break.

## Done when

- [ ] A test: the Shell prints `ESC[6n`, another tab is shown and then this one again, and the Device gets exactly one answer.
- [ ] The same for `ESC[c`, and while a Sign-in Prompt waits: its answer stays empty.
- [ ] New Shell while the old one still prints: nothing of the old one shows.
- [ ] A test: a transcript over the limit starts at the beginning of a line.

## Comments

- 2026-12-24: Built, not compiled and not run (agents working in parallel only write code): the boxes above stay open until the tests pass.
  - **The flag does not work.** Events are not delivered before `write_bytes` returns: nsh-core's `Scope::emit` puts them in a queue that is delivered later. So the fallback is used: `without_questions` (new `devices/replay.rs`) takes the questions out of what is replayed. It reads the sequences with `vte`, and takes out those that nsh's emulator answers and the others that emulators commonly answer (`CSI ? … $ p`, `CSI > q`, `OSC 11 ; ?`, `DCS $ q`, …), so another engine (ticket 12) needs no change here.
  - The transcript itself keeps them: Copy all reads the Terminal, and `shell_tail` already drops sequences.
  - `keep_last` cuts the transcript at the beginning of a line; with no line break in it (a full-screen program), at an escape sequence, else at a whole character.
  - `term_input`: while connecting, a sequence (an answer to a question in the Sign-in Prompt's title, an arrow key) is no longer added to the answer.
  - New Shell while the old one prints: `start_shell` already drops the old one's output by `shell_gen`. Only a test was added.
  - Known: a question printed while the tab's Terminal is not shown gets no answer at all. Before, it was answered on coming back, often long after the program stopped waiting.
  - Tests: `devices/replay.rs` (unit) and `tests/devices_files/device_shell_input.rs` (the folder is `devices_files`; there is no `tests/devices/`). From `crates/log_nsh`:
    - `../../scripts/agent-cargo.sh cargo nextest run --lib devices::replay`
    - `../../scripts/agent-cargo.sh cargo nextest run --test devices_files device_shell_input`
