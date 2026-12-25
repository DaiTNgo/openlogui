# 06: Run, Stop and Run again in the tab's head

**What to build:** one button runs the command, in one place, whichever view shows. The result view keeps a thin line with where it ran and how it went, then the output.

Today Run is in the head on the form only; the result has a second head under it that says `/name` again, with its own Run, Run again or Stop.

**Blocked by:** 05

**Status:** done 2026-12-25 on `claude/commands-redesign`, merged into local main

- [x] The head's button is Run on the form; on the result it is Run before the first run and after a cancelled one, Stop while it connects or runs, Run again after it ended. Its width does not change with its word
- [x] What each does is what the same button does today: Run asks what it must, Run again keeps the Device and the values
- [x] On the form while the command runs, the button is Stop too
- [x] Running from the form shows the result
- [x] The result's line: a dot and words for the state ("Done on cyber", "Failed on …"), then "Change Device…". Not run yet: "Not run yet". The second `/name` and its buttons are gone
- [x] The state is said in words, never by the dot's color alone
- [x] "Run on", the values asked, the question before running and the Device's sign-in lie over the output as today; Copy and Copy all stay in the right click
- [x] The tests on `cmd-try`, `cmd-res-run`, `cmd-res-again` and `cmd-res-stop` follow; every flow they cover still passes

## Comments

2026-12-25. Frame 6 of the design, which shows only a finished run with "Run" in the head; the words for the other states are settled here. `run_here(w, page, again)` is both Run and Run again.

2026-12-25. Done. Not seen in the running app.
