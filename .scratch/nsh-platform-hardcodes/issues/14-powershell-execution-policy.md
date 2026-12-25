# 14: Log Terminal: Windows PowerShell's policy can block the shell integration

Status: ready-for-human (built; waits for a run on Windows)
Priority: high

**Problem:** On Windows the Log Terminal starts `pwsh.exe`, else `powershell.exe` 5.1, with `-NoLogo -NoExit -Command ". 'integration.ps1'"` (`crates/log_core/src/terminal/integration.rs`, `launch`). The default execution policy of Windows PowerShell 5.1 on Windows clients is Restricted: no script file runs. Without the script there are no command marks, and the session goes to its fallback: each line in a shell of its own, so `$env:X=…`, functions and aliases are lost between lines. zsh and bash on macOS never meet this.

**What to build:** Pass `-ExecutionPolicy Bypass` for this process only (it changes no setting of the user's). A Group Policy still wins over it: then the note should say that the policy blocks scripts, not only "Your shell gives no command marks". Passing the script's text instead of a file is another way; do not use it to get around a Group Policy.

- [ ] PowerShell 5.1 with the default policy: marks work, a variable set on one line is there on the next
- [x] The user's own policy is unchanged
- [x] Blocked by Group Policy: the note says so
- [ ] `cargo test --test terminal_windows` run on Windows for the first time (its header says NOT YET RUN)

Found by reading the source on 2026-12-25; not reproduced on Windows.

**Done 2026-12-25:** `-ExecutionPolicy Bypass` for the process. A script still blocked is told by the app's own mark `133;P;blocked`, and the panel's note names the policy. Not run on Windows: the boxes about real PowerShell and `terminal_windows` stay open. Unit tests take the platform as a parameter; nothing was run on Windows, so the boxes left open need a look there.
