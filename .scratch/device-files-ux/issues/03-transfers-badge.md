# 03: Running count on the Transfers button

**Status:** ready-for-agent

See `../PRD.md`. Code: `crates/log_nsh/src/devices/dock.rs` (the foot row of the right dock).

## Done when
- The Transfers button in the right dock foot shows the number of running transfers (hidden at 0); click switches to the Transfers panel; label readable by screen reader ("Transfers, 2 running").
- Counts agent transfers too. No layout shift when the badge appears.
- Test: count follows start, finish, cancel.
