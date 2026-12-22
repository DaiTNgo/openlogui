# 12: ADB reconnect runs `adb start-server` every second; retry policy copied around

**Type:** task

**Status:** needs-triage

**Blocked by:** None

## Problem

- Each supervisor retry calls `reach` → `ensure_server` (`log_core/src/adb/live.rs:481`), which starts a server when none answers. Over USB, `give_up_after` is `None` and `backoff_max` is 1 s (`adb/live.rs:376-383`). If another tool kills the server or adb is missing, the app runs `adb version` / `start-server` once a second for as long as the Logcat is open; on an SSH Device it does it remotely (`:401`). This also fights the user's own `adb kill-server` (ADR-0033: Restart is the user's action).
- Retry constants are copied: `cdp/hub.rs:156-158` repeats the supervisor's by hand, `remote/forward.rs:65-66` uses 2 s→30 s, `term_shell.rs:56` a 60 s lockout, `live/command.rs:28-29` its own copy.

## What to build

- Start the adb server at most once per user action (open, Reconnect, Restart); after that, retries only probe, with the normal backoff.
- One `RetryPolicy` value in `live/supervisor`, used by every reconnecting part.

- [ ] A killed adb server is not restarted by the app without a user action
- [ ] One retry policy definition
