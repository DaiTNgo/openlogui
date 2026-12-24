# 11: Unbounded channels left on CDP, local files, Device shells and Commands

**Type:** task

**Status:** needs-triage

**Blocked by:** None. Related: 01.

## Problem

The live protocol is bounded (`Outbox`, capacity 32), but several paths bypass it:
- Browser console: `cdp/hub.rs:251` (`open_tab`) and `cdp/connection.rs:90-91` are `async_channel::unbounded`. The bounded `merged_rx` (1024, `live/browser_console.rs:339`) only moves the pile-up upstream. A page logging in a tight loop grows memory without limit.
- Local file source: `live/local.rs:32-33` unbounded plus a sleep loop (`while events.len() >= 4 … sleep(10ms)`, `:315`) that does not hear Close while it waits, and does not use `Outbox`.
- Device Shell / Pipe output (`device/ssh.rs:683-684, 731-732`, `device/adb.rs:528`) and Commands (`commands/engine.rs:507`): `unbounded_channel`. A `cat` of a big file floods memory.
- `pattern/scan.rs:163` unbounded.

## What to build

- CDP: bounded channels, drop-and-count (as ADR-0041 already specifies for UDP), the count shown like `Skipped`.
- Local files: port to `remote_channels()` / `Outbox`.
- Shell, Pipe, Commands: bounded, the reader waits (backpressure to the remote side).

- [ ] No unbounded channel carries log lines or command output
- [ ] Close is heard while a source waits for room

## Comments

**2026-12-24.** The Device Shell, `Pipe` and Commands part is built in `.scratch/device-shell-stability/` (06 and 10): the reader waits, by a channel bounded by bytes (`log_core::device::output`, 256 KiB). Compiled and tested after merging. Left here: CDP, local files and `pattern/scan.rs`.
