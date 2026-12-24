# 14: Enter starts the Device Shell again whenever there is none

**Status:** ready-for-agent

**Blocked by:** 04 (it tells `exit` from a lost connection), 05 for ADB

## What happens

Enter in the Device Shell connects again only while the Device is `Conn::Off`: after a first connection that failed or was cancelled. In every other state with no Shell, `term_input` (`crates/log_nsh/src/devices/shell.rs`) sends the key to a Shell that is not there, and it is dropped without a word:

| State | Enter today | Other way |
|---|---|---|
| Connection lost | dropped | the app retries; "Retry now" on the banner |
| `exit` | dropped | right click, New Shell |
| Connected, but the Shell could not start | dropped | right click, New Shell |

**The banner is wrong after the last retry.** `retry_later` (`devices/conn.rs`) gives up after 5 tries (ADB over Wi-Fi: 12; ADB over USB: never), but the banner in `devices/tab.rs` still says "retrying (6)". The Devices dock's "connection lost, retrying" has the same fault, also for a Device that asks questions, which is never retried by itself.

Found by reading the code on 2026-12-24; not run.

## What to build

**Decided 2026-12-24 by the user:** Enter works in every state with no Shell, and the wrong "retrying" is fixed.

1. Enter, and what the terminal says:

| State | Line in the terminal | Enter |
|---|---|---|
| Lost, a retry is waiting | `Connection lost. Reconnecting… Press Enter to try now.` | connects now |
| Lost, no more retries | `Could not reconnect: <reason>. Press Enter to try again.` | connects now |
| Lost, the Device asks questions | `Connection lost. Press Enter to connect again.` | connects, its questions in the terminal |
| `exit` | `The shell ended. Press Enter for a new one.` | New Shell |
| The Shell could not start | `Could not start a shell: <reason>. Press Enter to try again.` | New Shell |

   Each line is said once per loss, not once per retry. The new Shell goes on under it: what was on the screen stays.
2. "No more retries" is a state the app keeps, not worked out from the count in each place. The banner, the dock and the status bar read it, and say that it stopped, with "Retry now" still there.
3. A try begun by the user cancels the one waiting on a timer. Enter during a try starts no second one. After a try by the user fails, the automatic ones start over from the first wait.
4. Other keys are dropped while there is no Shell and never sent later, so a half-typed command cannot run in the new one. A paste with a line break in it is not an Enter.
5. The lines above must be readable when a full-screen program was running: before saying one, leave the alternate screen, show the cursor, and end the color, application cursor and bracketed paste modes it left on. Else the message, and the new Shell, are drawn over `vim`'s screen.

"Retry now" and New Shell stay.

## Done when

With `FakeRemote`:

- [ ] Enter works in each of the five states, with the line shown; other keys and a pasted `ls\n` do nothing, then or later.
- [ ] After the last retry the banner and the dock no longer say "retrying"; Enter and "Retry now" both connect.
- [ ] Enter just before the timer fires: one connection is made, not two. Enter pressed five times: one.
- [ ] A connection lost while the alternate screen is on: the line shows on the normal screen, and the new Shell too.

Over the test sshd:

- [ ] Cut the connection until the retries run out, bring it back, press Enter: a new Shell takes a command.

## Comments

- 2026-12-24: Built, not compiled, not run and not seen on screen (agents working in parallel only write code): the boxes above stay open until the tests pass.
  - `Rt::retry` (`devices/state.rs`) is what a lost connection does next: `Waiting`, `Trying` or `Stopped`. The banner, the dock and the status bar read it. A stopped one says "stopped retrying", a Device that asks questions "waits for you". `Rt::retries` stays the count of failed tries since the loss: commands that wait for a Device see a failed try by it.
  - `shell_again` (`devices/shell.rs`) is what Enter does with no Shell. `connect` is the user's try: the automatic ones start over after it, and the one waiting on its timer is dropped (it looks at the connection's generation). `Side::starting` keeps a second Enter from opening a second Shell.
  - `say_after_program` leaves the alternate screen and ends the modes first. It also ends a scroll region and the line drawing characters, which `vim` and `mc` leave behind in the same way.
  - The code said otherwise in one place: a lost Device whose try asked something and then failed went to "Not connected", with "Could not connect". It stays lost now, with "Could not reconnect".
  - "Could not reconnect" is said once per loss. The exception is a Device that asks questions: each of its tries is the user's own, so each says how it went.
  - An ADB Device over USB is retried for ever, so it never says "Could not reconnect".
  - New Shell while the connection is lost connects first, as Enter does. Before, it tried to open a Shell on the lost connection.
  - A Device Browser is not changed: its hub retries for ever, and its bar says so.
  - `device_shell_input.rs` did not compile after 06 was merged: its played Shells gave a plain channel where `Shell::output` is now an `OutputReceiver`, and never said why they ended. Both are fixed there, and the new tests use the same Shells.
  - Tests, from `crates/log_nsh`:
    - `../../scripts/agent-cargo.sh cargo nextest run --test devices_files device_shell_again device_shell_input device_shell_end devices::`
    - over the test sshd (`scripts/ssh-test-env.sh`): `../../scripts/agent-cargo.sh cargo nextest run --test devices_files device_shell_sshd`
