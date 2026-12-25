# 01: A saved line loses the folder it was typed in

**What to build:** a command saved from the Terminal does what the line did, in the folder where it was typed.

**Type:** bug

**Blocked by:** None in this folder (see "Before starting" in the README)

**Status:** done

Every `!` line runs in the Terminal's own shell, so a `cd` stays. A command's step runs on its own and starts in the home folder. `commands::save_line` keeps the text only:

1. `!cd ~/app`
2. `!./deploy.sh staging` (works)
3. "Save as command", Save, then `/deploy`
4. It runs `./deploy.sh staging` in the home folder: "No such file or directory"

Found by reading the code, not by running it. Write the failing test first.

- [x] A `!` line of the console remembers the folder and the home folder of the shell when it was sent, not those at the time of saving: a later `cd` changes nothing
- [x] Saved from `~/app`, the step is `cd ~/app && ./deploy.sh staging`, in Script to read and change
- [x] In the home folder, or where the folder is not known (first line of a shell, a line that ran on its own because the login shell is fish or csh), nothing is put before it
- [x] The whole path is used, never the one cut for the prompt (`prompt_dir` cuts past 32 characters). A folder under home is written `~/…`, so the command also fits another user; another one is absolute
- [x] A folder with a space or a quote is quoted, with `~/` left outside the quotes
- [x] Copy, Copy all and ↑↓ still give the line as typed
- [x] Tests: unit tests for the text (home, under home, absolute, quoted, unknown); a headless one that types `!cd`, a line, `!cd` elsewhere, saves the line and reads `commands.toml`. The `echo` case in `tests/terminal_commands/terminal.rs` keeps passing

## Comments

2026-12-25. `Term::cwd` holds the latest folder per Log Space and Device, told by `Sink::cwd` when a command ends; `run_now` says the line (`Kind::You`) before it runs, so the folder can be taken there. `Line` (`live/console/state.rs`) has no place for it yet. `terminal::shell::quote` quotes a word.

2026-12-25. Done. The folder is taken when the shell gets the line (`Sink::feeding`), not when the line is said: only then is it known that the line runs in that shell, and a line that ran on its own keeps no folder. `Typed` on `Line` holds it, `terminal::step_in` writes the step. Tests: `tests/terminal_commands/terminal_save_line.rs`.
