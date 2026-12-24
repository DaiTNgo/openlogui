# 09: After one failed start, `!` lines keep no state for 60 s

**Status:** ready-for-agent

**Blocked by:** None

## What happens

When the Terminal's shell cannot start, `run` (`log_nsh/src/terminal/shell.rs`) sets `failed`, and for `RETRY` (60 s) each `!` line runs on its own. Nothing clears `failed` when the Device connects again.

So a `!` line typed while the connection is down makes every line of the next minute run on its own, also once connected: `cd`, `export` and aliases are silently not kept. The console says so once, at the failure, and that line may have scrolled away.

The wait is right for its first purpose: a shell whose rc file hangs must not cost 10 s on every line.

**ADB:** `AdbRemote` has no `pipe` (`log_core/src/device/adb.rs`), so it gets the default of `remote.rs:232`, "cannot run commands". Every `!` line on an ADB Device runs on its own, and the note comes back every 60 s, although exec does run. `CONTEXT.md` (Terminal) promises a shell of its own there too. Adding it is ticket 11.

## What to build

1. Tell the reasons apart: no session (`pipe` returned an error, or the connection ended while starting) sets no wait, or one cleared on reconnect. A shell that did not get ready in `START_WAIT` keeps the 60 s.
2. A Device refusing one more session (`MaxSessions`) keeps the wait too: it is not a lost connection.
3. A Device with no `pipe` (ADB until 11, and one without shell v2 after it) is not a lost connection either: it is said once, as for fish, and not tried again. Without this, point 1 would repeat the note on every line over ADB.
4. When the wait ends or is cleared, the next line starts the shell in the last folder, with the existing "Shell restarted" note.

## Done when

- [ ] A test: a start fails while disconnected; after connecting, the next `!cd /tmp` and `!pwd` give `/tmp`.
- [ ] A test: a shell that never gets ready is still not tried again within 60 s.
- [ ] A test: on a Device with no `pipe`, the note comes once and each line still runs.
