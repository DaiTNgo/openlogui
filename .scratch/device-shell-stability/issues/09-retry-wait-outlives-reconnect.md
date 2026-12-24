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

## Comments

**2026-12-24:** built, not run (no build, check or test was run: several agents share the machine). Every box above waits for a run.

`start` (`terminal/shell.rs`) now says why there is no shell (`NoShell`), and `run` acts on it:

| Reason | When | Next line |
|---|---|---|
| `Lost` | the pipe failed, did not answer or ended while starting, and the session is down | tries again |
| `Later` | the same with the session up (`MaxSessions`, a shell that exits at once), or not ready within `START_WAIT` | on its own for 60 s |
| `Never` | the Remote has no `pipe`, or the login shell is fish or csh | on its own, said once, in this run of the app |

- "The session is up" is `Remote::live_settings`, which already exists; `log_core` is not changed. An error that starts with "<name> is not connected" is `Lost` too.
- No `pipe` is known by the words of the trait's default, "<name> cannot run commands". Ticket 11 can return the same words for a device without shell v2.
- `AdbRemote` has no `live_settings`, so with the `pipe` of ticket 11 every ADB failure but a hang would count as `Lost`. Ticket 11 should add it.
- Over SSH a `!` line may connect by itself (`RemoteHub::session_with`, without questions), so the next line can bring the connection back.
- A line typed while the connection is down still goes to `exec`, which says its own error after the note. When the network answers nothing at all, each such line waits up to 10 s for the pipe; before, only the first of a minute did.

To run, from `crates/log_nsh` (the hang test takes over 10 s):

```
../../scripts/agent-cargo.sh cargo nextest run --lib terminal::shell
../../scripts/agent-cargo.sh cargo nextest run --test terminal_commands terminal_shell
```
