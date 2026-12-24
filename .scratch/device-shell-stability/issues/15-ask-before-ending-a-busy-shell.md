# 15: Closing the tab cuts a running command without a question

**Status:** ready-for-agent

**Blocked by:** 01 (its real sshd is what tells busy from idle)

## What happens

Closing a Device's tab (its x, a middle click, the close Command) is its disconnect: `tab_closed` (`log_nsh/src/devices/conn.rs`) ends the Shell at once. A build or a copy running there is cut, and the screen is gone. Disconnect and **New Shell** (`start_shell`) do the same. Only edited files that are not uploaded are asked about today (`ask_before_close`, `devices/edit.rs`).

## What to build

When a program runs in the foreground of the Device Shell, closing the tab, Disconnect and New Shell first ask: the Device's name, that a command is running and will be cut, and the program's name if it is known. Buttons: **Cancel** (the default, also Esc) and one that says what happens ("Close Tab", "Disconnect", "New Shell").

- **Busy** means the terminal's foreground process group is not the login shell's. The app knows the shell's pid over SSH (used by `shell_cwd`), so it can read the group of that pid: `/proc/<pid>/stat`, or `ps -o tpgid=` where there is no `/proc`. `vim`, `sudo -i`, `docker exec` and a nested `ssh` count as busy. A job in the background (`&`) does not.
- **Idle never asks.** A Shell at its prompt closes as today.
- **Not knowable** (ADB, which gives no pid today; no `/proc` and no `ps`; no answer within 1 second; connection lost): closes as today, with no question. Write under `## Comments` if ADB could tell cheaply.
- The check must not freeze the window, and a second close during it must not ask twice.
- With files not uploaded as well, one question follows the other; Cancel in either keeps the tab.
- The MCP close goes through the same check as edited files do (`mcp/groups.rs`): an agent does not cut the user's command silently.
- Removing the Device already asks, if it does: do not add a second question there.
- Quitting the app: only `on_app_quit` was found in nsh-core, which does not look able to stop a quit. Check; if it cannot, leave quitting as it is and write that down.

## Done when

- [ ] Over the real sshd of 01: `sleep 100` running is busy, the prompt is idle, `sleep 100 &` is idle.
- [ ] Closing a busy tab asks; Cancel keeps the Shell and the command; the other button closes.
- [ ] The same for Disconnect and New Shell; an idle Shell asks in none of the three.
- [ ] No answer from the Device: the tab closes after at most 1 second.
- [ ] The dialog is made of kit components.
