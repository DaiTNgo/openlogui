# Save typed lines as a command (design 2026-12-25)

A line typed with `!` in the Terminal becomes a Terminal Command in two actions: press "Save as command", Enter. Lines typed before it can join it.
Design: https://claude.ai/artifact/HdDUWg5sek1An7B9hc8vuy (private to the user). Four frames; frame 1 is clickable.

Accepted by the user on 2026-12-25, after a first version was refused: it had a mode to pick lines, a prefilled dialog, "Make a value" and a warning about `export`. Whoever creates in a hurry must not have to understand something first. What the app can work out it does without a word; options are for editing.

There is no Record button (as in MobaXterm): it must be pressed before one knows the line is worth keeping, and it records the mistakes too. The Terminal already holds what was typed.

| Ticket | What | Blocked by |
|---|---|---|
| 01 | A saved line runs in the folder it was typed in (bug) | none |
| 02 | One row under the line: name, Save, and what was saved said there | 01 |
| 03 | Add line above | 02 |
| 04 | Some lines are saved as other text than was typed (bug) | none |
| 05 | `{…}` in a typed line is taken for a value (bug) | none |
| 06 | Saving can replace a command (bug) | none |
| 07 | Small gaps of the saved row | none |

## Before starting

- `claude/commands-redesign` was not in `main` on 2026-12-25 and rewrites much of `commands/actions.rs` (`save_line` and `name_for` are there too). Start after it is merged.
- Ticket 02 here covers the "Save as command" row of `next-step-in-place` 02 (a bad or taken name). Whoever does one ticks it off in the other.

## Holds for every ticket

- Files: `live/console/{panel,actions,state}.rs`, `commands/actions.rs`, `terminal/`. Components from `kit/`, sizes and colors from tokens.
- How a command is stored and run does not change: a step runs on its own (`terminal/exec.rs`), never in the Terminal's shell (rule 52).
- Test only what is related: `terminal_commands` and the unit tests of what changed, through `scripts/agent-cargo.sh`; then `scripts/check_layout.sh`.
- The design is light only. Check the dark theme as well.

## Left out on purpose

Values (`{env}`) are written when the command is edited. The Set is always My commands; "Move to Set" is in ⋯. The Device Shell has no "New Command from Selection…" yet.
