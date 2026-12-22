# 06: A View remembers how far it has worked

**What to build:** For each View (the window's and each Agent Tab's), what it last worked out for the Log Space shown: which Log Space, its lineage, how many rows it covered, and the inputs of that work (Filter, time range, Highlight Rules in force). On each Live batch the View can say either "the same as before, rows added from N" or "work everything out again", and says why in the second case (lineage changed, Filter or time range changed, rules changed, Log Space changed). Nothing is skipped yet: this ticket only makes the answer available and tested; 07 and 08 use it.

**Blocked by:** 05 (probe)

**Status:** done

- [x] A batch that only appends rows to the same lineage with the same inputs answers "grown from N".
- [x] A changed lineage (trim, Row Order, a file rewritten), Filter, time range, Highlight Rules or Log Space answers "again", with the reason.
- [x] A run that was stopped never counts as work done (as `run_commits` / `pass_commits` / `paint_commits` today).
- [x] Tests cover each answer, with no GUI.

## Comments

Done on branch `claude/rebuild-06-remember-d1b879`. New `crates/log_nsh/src/filter/worked.rs`: `Memory<I: Inputs>` with `answer(build, rows, &inputs) -> Answer::{Grown{from}|Again{reason}}`, `done(...)`, `forget()`; `Reason` = First / LogSpace / Lineage / Shrunk / Filter / TimeRange / Rules. `Build` (key + `Space::lineage`) is the existing type from `ws`. Inputs: `PassInputs` (FilterState + typed time_from/to) and `PaintInputs` (rules in force). The seam knows nothing of the Filter's internals.
Wiring (`filter/compute.rs`, `ViewRuns` + `FilterHl` fields `pass_done` / `paint_done`): each effect asks `answer` at its start (`_may`, unused yet) and records `done` only inside the commit branch, so a stopped run never counts. Rows covered are read inside `with_rows` (`Rows::len`), not before, so rows that arrive during the run are not skipped by 07/08. Effects still test/paint all rows.
For 07: a relative time bound (`-5m`) is compared as typed, so `answer` says Grown while the newest time moves; 07 must still test all rows then.
Ran: `cargo nextest run --lib worked` (9 new tests pass) and `--lib filter::` (21 pass); `scripts/check_layout.sh` ok. No GUI test, no build/run.
