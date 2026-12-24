# 15: Closing the tab cuts a running command without a question

**Status:** built, not run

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

## Comments

**2026-12-24, built, not run.** Nothing was compiled or run (agents in parallel). Only the shell script of the check was tried by hand on this Mac, against a `bash` on a pty: prompt idle, `sleep &` idle, `sleep` busy. The `/proc` half of it was not tried.

- **The check** is `Remote::shell_foreground(device, pid) -> Option<Foreground>` (`Idle`, `Busy(name)`; `None`: not known), in `log_core/src/device/remote.rs`, `ssh.rs` (`FOREGROUND_SCRIPT`, one second for the connection and the command together) and `fake.rs` (`run_in_shells`). It reads the shell's process group and the terminal's foreground group; the same group is the prompt.
- **The question** is `devices/ending.rs`: `end_shell(w, name, End::{CloseTab, Disconnect, NewShell})`. The window has its own second as well, so a stuck call cannot hold the tab. A second close while the Device is asked changes nothing; while the question is up it shows the tab again. The question goes by itself when the Shell ends. Cancel has the focus; Esc, Enter and a press outside all keep the Shell. Esc is bound by the question itself: with the focus on a button, the app's own `on_key("escape")` in `lib.rs` hears the key before the dialog does.
- **An idle tab now closes after the answer**, a round trip later, not in the same moment: the app cannot know before.
- **Files not uploaded** are asked about first, then the command (`edit::after_change`).
- **Disconnect** has no button in the app: it is the Command (`devices.disconnect`). Its answer is `connected: false` as before when nobody has to be asked, and `connected: true, disconnecting: true` with a hint while the check runs.
- **MCP `close_tab`** waits for the check and says `closed: false, asked: "a command runs in its Shell"` when the user is asked.
- **Remove, rename** and cancelling a connection being made go straight, with no second question.
- **ADB** closes with no question. It could tell cheaply: start the shell with the line that prints its pid, as SSH does, and read `/proc/<pid>/stat` with a second `adb shell` command. Not done: it is in `adb.rs`, another ticket's file.
- **Quitting is left as it is**, and the ticket's reading was incomplete: `on_app_quit` cannot stop a quit, but nsh-core 0.11 also has `on_quit_request` (`nsh_core::element::desktop`), which can hold one until the app calls `quit()`. Using it needs one question over all Devices, asked in `lib.rs`, so it is the owner's choice and a ticket of its own.

Tests, from `crates/log_nsh` unless said:

- `../../scripts/agent-cargo.sh cargo nextest run --test devices_files device_shell_ending device_files_edit devices::`
- `../../scripts/agent-cargo.sh cargo nextest run --test mcp_otel mcp_agent_group`
- `../../scripts/agent-cargo.sh cargo nextest run --test terminal_commands agent_commands`
- From the repo root: `scripts/agent-cargo.sh cargo test -p log_core --lib device::ssh`
- With the sshd of 01 (`scripts/ssh-test-env.sh`): `scripts/agent-cargo.sh cargo test -p log_core --test device_shell_sshd`, and in `crates/log_nsh` `--test devices_files device_shell_sshd`
