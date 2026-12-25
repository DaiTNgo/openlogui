# 04: Some lines are saved as other text than was typed

**What to build:** a saved line runs the same shell text as the line did.

**Type:** bug. **Severity:** high. **Blocked by:** None.

**Status:** done

| Typed | What happens | Where |
|---|---|---|
| `!find . -name '*.log' -exec ls {} \;` in `~/app` | The last `;` is cut: `cd ~/app && find … {} \`. "no terminating ;". An added line loses it too | `terminal/step.rs`, `grouped`: `trim_end_matches([' ', ';'])` |
| `!/usr/bin/journalctl -u api` in the home folder | The step starts with `/`, so it is read as a nested command: "No command /usr/bin/journalctl" | `save_row.rs` `step`; `commands/engine.rs` `expand` |
| `!! grep -q ERROR app.log` | The shell ran `! grep …`; saved without the `!`, it means the opposite | `save_row.rs` `cmd_of`; `expand` strips one more `!` |
| `!ls; echo \&` in `~/app` | `{ ls; echo \& }`: a syntax error in bash and dash | `step.rs`, `grouped`: `ends_with('&')` |

The first and the last came with ticket 03. The second and third are older than this folder; a folder before the line hides the second.

- [x] An escaped `\;` or `\&` at the end is part of the line, alone, joined and in `{ …; }`
- [x] A step that starts with `/` or `!` is written with a `!` before it, as the engine wants a path
- [x] Only the `!` that makes it a shell line is taken off
- [x] Unit tests for each row in `step.rs`; headless tests that save **and run** the first two from the home folder and from `~/app`

## Comments

2026-12-25, review of `main` at dd1f6b5c. Rows 1 and 4 were run in real shells, rows 2 and 3 read through. 21 other shapes of line gave the same output as typed, in bash and zsh.

2026-12-25: Fixed on `claude/save-typed-lines-fixes`. `scan` tells where the last `;` or `&` is instead of the text being trimmed; `model::shell_step` writes the `!` before a path or a `!`.
