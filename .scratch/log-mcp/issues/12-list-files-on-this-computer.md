# 12: list gives the files under --root

**Type:** AFK. **Status:** done, in local main (2026-12-25). **Blocked by:** None.

`list` is for Devices only: without `--devices` it is refused, with `dir` or without. `open` refuses a folder ("not a file"). An agent with no shell cannot learn which logs there are; it must be told a path or guess a glob.

## What to do

- [x] `list` without `device` and with `dir`: the files and folders in it, newest first, with size and time, in the table a Device's folder gives.
- [x] `list` with neither: the `--root` folders, and with `--devices` the Devices as today.
- [x] `dir` goes through the guard of `roots.rs`: resolved, symbolic links included, and refused outside the roots with the same words. An entry that is a link leading outside is not described.
- [x] `limit` holds, and the answer says how many entries were left out.
- [x] Works without `--devices`. With only `--devices` and no `--root`, a local `dir` is refused.
- [x] The description of `list` and `README.md` say it.

**Done when:** `tests/stdio.rs` covers a root, a folder in it, a folder outside, a link leading outside, and the limit.

## Comments

**2026-12-25:** coded on `worktree-agent-a6918636edf9065a8` (`435d7f66`), tests written, nothing compiled or run yet, not merged. The boxes stay open until the tests pass. Links leading outside are only counted, together with broken ones.

**2026-12-25, later:** merged with the other tickets on `claude/mcp-tickets` (`de4f2378`); the related tests pass there without a fix. Tried on `logs/big-1m.log` too.
